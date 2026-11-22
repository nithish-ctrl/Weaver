// Runs the REAL firmware (cnc_mcu.ino) on a PC against a fake Arduino.h.
// Simulated time: every loop() call advances micros() by 1 us; delayMicroseconds() adds its delay.
// Every digitalWrite is recorded, so we can count STEP edges and measure their timing.
#include "Arduino.h"
#include <functional>
unsigned long g_now = 1000;
std::vector<PinEvent> g_events;
int g_pin[64] = {0};
FakeSerial Serial;
#include "cnc_mcu.ino"

static int fails = 0;
#define CHECK(cond, ...) do { if (!(cond)) { printf("FAIL line %d: %s | ", __LINE__, #cond); printf(__VA_ARGS__); printf("\n"); fails++; } } while (0)

static int count_sub(const std::string &s, const std::string &sub) { int n = 0; size_t p = 0; while ((p = s.find(sub, p)) != std::string::npos) { n++; p += sub.size(); } return n; }
static void run_until(std::function<bool()> done, unsigned long max_us) { unsigned long end = g_now + max_us; while (!done() && g_now < end) { loop(); g_now += 1; } }
static void run_for(unsigned long us) { run_until([] { return false; }, us); }
// Host behaviour: send one line, wait for one more "ok" / "err".
static void send(const std::string &l) {
  int before = count_sub(Serial.out, "ok\n") + count_sub(Serial.out, "err");
  Serial.in += l + "\n";
  run_until([&] { return count_sub(Serial.out, "ok\n") + count_sub(Serial.out, "err") > before; }, 2000000);
}
struct Steps { int net[3] = {0,0,0}; int edges[3] = {0,0,0}; std::vector<unsigned long> times[3]; };
static Steps analyse(size_t from = 0) {
  Steps s;
  // replay events in order to know the DIR level at each STEP edge
  int pinstate[64] = {0};
  for (size_t i = 0; i < g_events.size(); i++) {
    const PinEvent &e = g_events[i];
    pinstate[e.pin] = e.val;
    if (i < from) continue;
    for (int a = 0; a < 3; a++) if (e.pin == STEP_PIN[a] && e.val == HIGH) {
      s.edges[a]++; s.net[a] += pinstate[DIR_PIN[a]] ? 1 : -1; s.times[a].push_back(e.t);
    }
  }
  return s;
}

int main() {
  setup();
  CHECK(Serial.out == "ready\n", "%s", Serial.out.c_str());
  CHECK(g_pin[ENABLE_PIN] == HIGH, "drivers must start disabled");

  // --- 1. normal job ---------------------------------------------------------------
  send("E 1");
  run_for(10);
  CHECK(g_pin[ENABLE_PIN] == LOW, "E 1 enables drivers");
  send("L 100 -50 7 10000");
  send("L 0 0 0 5000");
  send("L 40 40 0 10000");
  send("F");
  Steps s = analyse();
  CHECK(s.net[0] == 140 && s.net[1] == -10 && s.net[2] == 7, "net %d %d %d", s.net[0], s.net[1], s.net[2]);
  CHECK(s.edges[1] == 90, "Y edges %d", s.edges[1]);
  if (s.times[0].size() >= 140) {
    long span1 = (long)(s.times[0][99] - s.times[0][0]);
    long span_all = (long)(s.times[0][139] - s.times[0][0]);
    CHECK(labs(span1 - 9900) <= 10, "segment 1 X span %ld (want 9900)", span1);
    CHECK(labs(span_all - 24900) <= 10, "3 segments X span %ld (want 24900: 10000 + 5000 dwell + 10000 - 100)", span_all);
  } else {
    CHECK(false, "only %d X steps, can't check timing", (int)s.times[0].size());
  }
  Serial.out.clear();
  Serial.in += "?";
  run_for(5);
  CHECK(Serial.out == "pos 140 -10 7 q 0\n", "status '%s'", Serial.out.c_str());

  // --- 2. seamless joins: steps evenly spaced across segment boundaries --------------
  size_t mark = g_events.size();
  Serial.out.clear();
  Serial.in += "L 10 0 0 1000\nL 10 0 0 1000\nL 10 0 0 1000\n";   // all arrive at once
  run_for(5000);
  Steps j = analyse(mark);
  CHECK(j.edges[0] == 30, "edges %d", j.edges[0]);
  for (int k = 1; k < j.edges[0]; k++) {
    long d = (long)(j.times[0][k] - j.times[0][k - 1]);
    CHECK(labs(d - 100) <= 2, "gap %d = %ld us", k, d);
  }

  // --- 3. back-pressure: queue holds 24 + 1 executing; the 26th line waits ------------
  Serial.out.clear();
  std::string burst;
  for (int k = 0; k < 30; k++) burst += "L 1 0 0 10000\n";
  Serial.in += burst;
  run_for(200);
  CHECK(count_sub(Serial.out, "ok\n") == 25, "oks after burst: %d", count_sub(Serial.out, "ok\n"));
  run_for(12000);
  CHECK(count_sub(Serial.out, "ok\n") == 26, "one more ok after a segment finished: %d", count_sub(Serial.out, "ok\n"));
  run_for(400000);
  CHECK(count_sub(Serial.out, "ok\n") == 30, "all acked: %d", count_sub(Serial.out, "ok\n"));

  // --- 4. abort ------------------------------------------------------------------------
  send("P 200 1");
  run_for(10);
  CHECK(g_pin[SPINDLE_PWM_PIN] == 200 && g_pin[SPINDLE_DIR_PIN] == HIGH, "spindle on");
  mark = g_events.size();
  send("L 1000 0 0 100000");
  run_for(20000);
  Serial.in += "!";
  run_for(10);
  int at_abort = analyse(mark).edges[0];
  CHECK(Serial.out.find("aborted") != std::string::npos, "abort reply");
  CHECK(at_abort > 150 && at_abort < 250, "steps before abort %d", at_abort);
  run_for(100000);
  CHECK(analyse(mark).edges[0] == at_abort, "no steps after abort");
  CHECK(g_pin[SPINDLE_PWM_PIN] == 0, "spindle off after abort");

  // --- 5. errors -----------------------------------------------------------------------
  Serial.out.clear();
  send("L 1 2");
  send("Q 1");
  send("L " + std::string(80, '1'));
  // Wording is up to you: we only require one "err ..." reply per bad command, and no "ok".
  CHECK(count_sub(Serial.out, "err") == 3 && count_sub(Serial.out, "ok") == 0, "errors: '%s'", Serial.out.c_str());

  printf(fails ? "%d FAILURE(S)\n" : "all firmware checks passed\n", fails);
  return fails ? 1 : 0;
}
