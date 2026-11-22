/*
 * cnc_mcu.ino — the "muscle" half of the controller (reference solution).
 *
 * The PC (cnc_host, Rust) does all the thinking: G-code, arcs, acceleration. This firmware
 * only executes tiny pre-planned segments with accurate timing:
 *
 *   L dx dy dz us   queue: dx/dy/dz signed steps, spread evenly over `us` microseconds
 *   E 0|1           queue: stepper drivers off / on
 *   P pwm dir       queue: spindle PWM 0..255, direction 0 = CW, 1 = CCW
 *   C 0|1           queue: coolant off / on
 *   F               flush: reply "ok" only after everything queued has finished
 *
 * Every line is answered with "ok" (queued) or "err <reason>". The host waits for each
 * answer before sending the next line, so our small buffers can never overflow.
 *
 * Real-time single characters (handled the moment they arrive, no newline needed):
 *   ?   status: "pos <x> <y> <z> q <queued items>"
 *   !   abort: stop stepping NOW, clear the queue, spindle + coolant off. Replies "aborted".
 *
 * Tested logic: the step loop is the same algorithm as host/src/dda.rs (which has unit tests).
 * Works with the Arduino cores for Uno/Nano (AVR), ESP32 and RP2040 (Pico). Pins below are the
 * Arduino CNC Shield V3 layout — CHECK THEM AGAINST YOUR WIRING.
 */

#include <Arduino.h>
#include <stdlib.h>

// ------------------------------- configuration -------------------------------------------
const uint8_t NUM_AXES = 3;
const uint8_t STEP_PIN[NUM_AXES]   = {2, 3, 4};   // X, Y, Z
const uint8_t DIR_PIN[NUM_AXES]    = {5, 6, 7};
const bool    DIR_INVERT[NUM_AXES] = {false, false, false};  // flip if an axis runs backwards
const uint8_t ENABLE_PIN      = 8;   // A4988/DRV8825/TMC2208: LOW = enabled
const uint8_t SPINDLE_PWM_PIN = 11;
const uint8_t SPINDLE_DIR_PIN = 13;
const uint8_t COOLANT_PIN     = A3;
const uint8_t STEP_PULSE_US   = 4;   // A4988 needs >= 1 us high, DRV8825 >= 1.9 us
const unsigned long BAUD      = 115200;

// ------------------------------- the queue (ring buffer) ---------------------------------
enum Kind : uint8_t { K_MOVE, K_ENABLE, K_SPINDLE, K_COOLANT };

struct Item {
  Kind kind;
  long steps[NUM_AXES];
  unsigned long dur_us;
  int a, b;
};

const uint8_t QSIZE = 24;     // 24 * ~20 bytes: fits easily in an Uno's 2 KB of RAM
Item queue_[QSIZE];
uint8_t q_head = 0;           // index of the oldest item
uint8_t q_count = 0;          // how many items are waiting

bool  q_full()      { return q_count == QSIZE; }
Item& q_back_slot() { return queue_[(q_head + q_count) % QSIZE]; }  // fill, then q_count++
void  q_pop()       { q_head = (q_head + 1) % QSIZE; q_count--; }

// ------------------------------- executor state ------------------------------------------
bool busy = false;                    // currently executing a move
long abs_steps[NUM_AXES];
int8_t dir_sign[NUM_AXES];
long acc[NUM_AXES];                   // Bresenham accumulators
long total_ticks, ticks_done;         // ticks = steps of the dominant axis
unsigned long interval_us, rem_us, rem_acc;
unsigned long next_tick, seg_end;
unsigned long timeline;               // where the previous segment ended (for seamless joins)
bool timeline_ok = false;
long pos[NUM_AXES] = {0, 0, 0};       // absolute position in steps

// ------------------------------- serial input --------------------------------------------
char line[64];
uint8_t line_len = 0;
bool line_ready = false;
bool line_overflow = false;
bool flushing = false;

// "Has time `t` arrived?" — written so it still works when micros() wraps around after
// ~71 minutes (unsigned subtraction wraps too, and the cast makes "slightly past" positive).
inline bool reached(unsigned long now, unsigned long t) { return (long)(now - t) >= 0; }

void set_spindle(int pwm, int reverse) {
  digitalWrite(SPINDLE_DIR_PIN, reverse ? HIGH : LOW);
  analogWrite(SPINDLE_PWM_PIN, pwm);
}

void abort_all() {
  busy = false;
  q_head = q_count = 0;
  flushing = false;
  line_ready = false;
  line_len = 0;
  timeline_ok = false;
  set_spindle(0, 0);
  digitalWrite(COOLANT_PIN, LOW);
  Serial.println(F("aborted"));
}

void report_status() {
  Serial.print(F("pos "));
  for (uint8_t i = 0; i < NUM_AXES; i++) { Serial.print(pos[i]); Serial.print(' '); }
  Serial.print(F("q "));
  Serial.println(q_count);
}

// ------------------------------- step generation -----------------------------------------
void advance_tick_time() {
  next_tick += interval_us;
  rem_acc += rem_us;                       // carry the remainder, Bresenham-style
  if (rem_acc >= (unsigned long)total_ticks) { rem_acc -= total_ticks; next_tick += 1; }
}

void begin_move(const Item &it) {
  unsigned long start = timeline_ok ? timeline : micros();
  total_ticks = 0;
  for (uint8_t i = 0; i < NUM_AXES; i++) {
    dir_sign[i]  = it.steps[i] >= 0 ? 1 : -1;
    abs_steps[i] = labs(it.steps[i]);
    bool level = (it.steps[i] >= 0) != DIR_INVERT[i];
    digitalWrite(DIR_PIN[i], level ? HIGH : LOW);
    if (abs_steps[i] > total_ticks) total_ticks = abs_steps[i];
  }
  delayMicroseconds(2);                    // driver needs DIR stable before the first STEP
  for (uint8_t i = 0; i < NUM_AXES; i++) acc[i] = total_ticks / 2;
  ticks_done = 0;
  seg_end = start + it.dur_us;
  if (total_ticks > 0) {
    interval_us = it.dur_us / total_ticks;
    rem_us      = it.dur_us % total_ticks;
    rem_acc = 0;
    next_tick = start;
    advance_tick_time();
  }
  busy = true;
}

void step_tick() {
  uint8_t mask = 0;
  for (uint8_t i = 0; i < NUM_AXES; i++) {
    acc[i] += abs_steps[i];
    if (acc[i] >= total_ticks) { acc[i] -= total_ticks; mask |= (1 << i); }
  }
  for (uint8_t i = 0; i < NUM_AXES; i++) if (mask & (1 << i)) digitalWrite(STEP_PIN[i], HIGH);
  delayMicroseconds(STEP_PULSE_US);
  for (uint8_t i = 0; i < NUM_AXES; i++) {
    if (mask & (1 << i)) { digitalWrite(STEP_PIN[i], LOW); pos[i] += dir_sign[i]; }
  }
}

void start_next_item() {
  Item it = queue_[q_head];   // copy: the slot may be refilled once we pop it
  q_pop();
  switch (it.kind) {
    case K_MOVE:    begin_move(it); return;
    case K_ENABLE:  digitalWrite(ENABLE_PIN, it.a ? LOW : HIGH); break;
    case K_SPINDLE: set_spindle(it.a, it.b); break;
    case K_COOLANT: digitalWrite(COOLANT_PIN, it.a ? HIGH : LOW); break;
  }
  if (q_count == 0) timeline_ok = false;
}

void run_executor() {
  if (!busy) {
    if (q_count == 0) return;
    start_next_item();
    if (!busy) return;                    // it was an instant item (enable/spindle/coolant)
  }
  unsigned long now = micros();
  if (ticks_done < total_ticks) {
    if (reached(now, next_tick)) {
      step_tick();
      ticks_done++;
      if (ticks_done < total_ticks) advance_tick_time();
    }
  } else if (reached(now, seg_end)) {
    busy = false;
    timeline = seg_end;                   // next segment starts exactly where this one ended...
    timeline_ok = (q_count > 0);          // ...unless the queue ran dry (then: start "now")
  }
}

// ------------------------------- command parsing -----------------------------------------
bool parse_long(char *&p, long &out) {
  char *end;
  out = strtol(p, &end, 10);
  if (end == p) return false;
  p = end;
  return true;
}

void handle_line() {
  line_ready = false;
  if (line_overflow) { line_overflow = false; Serial.println(F("err line too long")); return; }

  char *p = line;
  char cmd = *p++;
  long v[4];
  Item &it = q_back_slot();

  switch (cmd) {
    case 'L':
      for (uint8_t i = 0; i < 4; i++) {
        if (!parse_long(p, v[i])) { Serial.println(F("err L needs dx dy dz us")); return; }
      }
      if (v[3] < 0) { Serial.println(F("err negative duration")); return; }
      it.kind = K_MOVE;
      for (uint8_t i = 0; i < NUM_AXES; i++) it.steps[i] = v[i];
      it.dur_us = (unsigned long)v[3];
      q_count++;
      Serial.println(F("ok"));
      return;
    case 'E':
    case 'C':
      if (!parse_long(p, v[0])) { Serial.println(F("err needs 0 or 1")); return; }
      it.kind = (cmd == 'E') ? K_ENABLE : K_COOLANT;
      it.a = v[0] != 0;
      q_count++;
      Serial.println(F("ok"));
      return;
    case 'P':
      if (!parse_long(p, v[0]) || !parse_long(p, v[1])) { Serial.println(F("err P needs pwm dir")); return; }
      it.kind = K_SPINDLE;
      it.a = constrain(v[0], 0, 255);
      it.b = v[1] != 0;
      q_count++;
      Serial.println(F("ok"));
      return;
    case 'F':
      flushing = true;                    // "ok" is sent by loop() once everything is done
      return;
    default:
      Serial.println(F("err unknown command"));
  }
}

void read_serial() {
  while (Serial.available() > 0) {
    char c = (char)Serial.peek();
    if (c == '!') { Serial.read(); abort_all(); continue; }
    if (c == '?') { Serial.read(); report_status(); continue; }
    if (line_ready) return;               // finish the current line first; leave bytes waiting
    Serial.read();
    if (c == '\r') continue;
    if (c == '\n') {
      line[line_len] = '\0';
      line_ready = (line_len > 0) || line_overflow;   // ignore empty lines
      line_len = 0;
      continue;
    }
    if (line_len < sizeof(line) - 1) line[line_len++] = c;
    else line_overflow = true;
  }
}

// ------------------------------- Arduino entry points ------------------------------------
void setup() {
  for (uint8_t i = 0; i < NUM_AXES; i++) {
    pinMode(STEP_PIN[i], OUTPUT);
    pinMode(DIR_PIN[i], OUTPUT);
  }
  pinMode(ENABLE_PIN, OUTPUT);
  digitalWrite(ENABLE_PIN, HIGH);         // drivers OFF until the host says "E 1"
  pinMode(SPINDLE_PWM_PIN, OUTPUT);
  pinMode(SPINDLE_DIR_PIN, OUTPUT);
  pinMode(COOLANT_PIN, OUTPUT);
  set_spindle(0, 0);
  digitalWrite(COOLANT_PIN, LOW);
  Serial.begin(BAUD);
  Serial.println(F("ready"));
}

void loop() {
  read_serial();
  if (line_ready && !flushing && !q_full()) handle_line();
  run_executor();
  if (flushing && !busy && q_count == 0) {
    flushing = false;
    Serial.println(F("ok"));
  }
}
