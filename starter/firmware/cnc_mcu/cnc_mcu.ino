/*
 * cnc_mcu.ino — YOUR firmware (the "muscle").                                         DAY 5
 *
 * Protocol (one command per line; answer every line with "ok" or "err <reason>"):
 *   L dx dy dz us   queue: dx/dy/dz signed steps, spread evenly over `us` microseconds
 *   E 0|1           queue: stepper drivers off / on
 *   P pwm dir       queue: spindle PWM 0..255, direction 0 = CW, 1 = CCW
 *   C 0|1           queue: coolant off / on
 *   F               flush: reply "ok" only after everything queued has FINISHED
 * Real-time single characters (act immediately, even mid-line):
 *   ?   print "pos <x> <y> <z> q <count>"
 *   !   abort: stop now, empty the queue, spindle + coolant off, print "aborted"
 * At boot print "ready".
 *
 * Test it WITHOUT hardware: run ..\pc_test\build_and_run.bat (it compiles this file against a
 * fake Arduino.h and checks step counts, timing, back-pressure, abort and error replies).
 * Then test WITH hardware by typing the protocol into the Arduino Serial Monitor.
 *
 * Golden rules for MCU code:
 *  - loop() must never block. No delay() while moving! Check micros() and return.
 *  - Translate host/src/dda.rs line by line: same accumulators, same remainder trick.
 *  - Compare times as (long)(now - t) >= 0 so it survives micros() wrapping (~71 min).
 */

#include <Arduino.h>
#include <stdlib.h>

// ------------------------------- configuration (CHECK AGAINST YOUR WIRING) --------------
const uint8_t NUM_AXES = 3;
const uint8_t STEP_PIN[NUM_AXES]   = {2, 3, 4};   // Arduino CNC Shield V3: X, Y, Z
const uint8_t DIR_PIN[NUM_AXES]    = {5, 6, 7};
const bool    DIR_INVERT[NUM_AXES] = {false, false, false};
const uint8_t ENABLE_PIN      = 8;   // LOW = drivers enabled (A4988/DRV8825/TMC2208)
const uint8_t SPINDLE_PWM_PIN = 11;
const uint8_t SPINDLE_DIR_PIN = 13;
const uint8_t COOLANT_PIN     = A3;
const uint8_t STEP_PULSE_US   = 4;
const unsigned long BAUD      = 115200;

// ------------------------------- the queue ----------------------------------------------
enum Kind : uint8_t { K_MOVE, K_ENABLE, K_SPINDLE, K_COOLANT };

struct Item {
  Kind kind;
  long steps[NUM_AXES];
  unsigned long dur_us;
  int a, b;            // extra arguments for E / P / C
};

const uint8_t QSIZE = 24;
Item queue_[QSIZE];
uint8_t q_head = 0;    // oldest item
uint8_t q_count = 0;   // number of items waiting
// TODO: little helpers: q_full(), "slot at the back" = queue_[(q_head + q_count) % QSIZE], q_pop()

// ------------------------------- executor state -----------------------------------------
// TODO: what do you need to remember while a move runs? (Look at dda.rs.)
//   busy flag, |steps| per axis, direction per axis, accumulators, total ticks, ticks done,
//   interval / remainder / remainder accumulator, next tick time, segment end time,
//   position in steps (for "?")
//   Bonus: "timeline" — start the next segment exactly where the last one ended, unless
//   the queue ran empty (otherwise tiny gaps between segments add up).

// ------------------------------- serial input -------------------------------------------
char line[64];
uint8_t line_len = 0;
bool line_ready = false;
bool flushing = false;

void read_serial() {
  // TODO: while bytes are available:
  //   peek: '!' -> read it, abort.   '?' -> read it, print status.
  //   if a complete line is already waiting to be handled: return (leave bytes in the buffer)
  //   read the byte; '\r' -> ignore; '\n' -> terminate the string, line_ready = true (if not empty)
  //   otherwise append (and remember an overflow if the line is too long)
}

void handle_line() {
  // TODO: line[0] is the command letter. Parse numbers with strtol(p, &end, 10)
  //   (if end == p there was no number -> reply "err ...").
  //   L/E/P/C: fill the slot at the back of the queue, q_count++, reply "ok".
  //   F: set flushing = true (the "ok" is sent later, from loop()).
  //   anything else: "err unknown command".
  line_ready = false;
}

void run_executor() {
  // TODO:
  //   not busy and queue not empty -> take the oldest item:
  //       E/P/C: do it right now (digitalWrite / analogWrite)
  //       L: set DIR pins, small delay, init accumulators + timing, busy = true
  //   busy -> if a tick is due (micros() reached next tick): pulse the axes that need it
  //           (STEP high, delayMicroseconds(STEP_PULSE_US), STEP low), update position,
  //           compute the next tick time.
  //           all ticks done and the segment's end time reached -> busy = false
}

// ------------------------------- Arduino entry points -----------------------------------
void setup() {
  for (uint8_t i = 0; i < NUM_AXES; i++) {
    pinMode(STEP_PIN[i], OUTPUT);
    pinMode(DIR_PIN[i], OUTPUT);
  }
  pinMode(ENABLE_PIN, OUTPUT);
  digitalWrite(ENABLE_PIN, HIGH);   // drivers OFF until the host says "E 1"
  pinMode(SPINDLE_PWM_PIN, OUTPUT);
  pinMode(SPINDLE_DIR_PIN, OUTPUT);
  pinMode(COOLANT_PIN, OUTPUT);
  Serial.begin(BAUD);
  Serial.println(F("ready"));
}

void loop() {
  read_serial();
  if (line_ready && !flushing && q_count < QSIZE) handle_line();
  run_executor();
  // TODO: if flushing and nothing is running and the queue is empty: flushing = false, print "ok"
}
