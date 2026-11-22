// Minimal fake Arduino API for testing firmware logic on a PC.
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <string>
#include <vector>
#include <cstdio>
#define HIGH 1
#define LOW 0
#define OUTPUT 1
#define A3 17
#define F(x) x
#define constrain(x, lo, hi) ((x) < (lo) ? (lo) : ((x) > (hi) ? (hi) : (x)))
extern unsigned long g_now;
struct PinEvent { unsigned long t; int pin; int val; };
extern std::vector<PinEvent> g_events;
extern int g_pin[64];
inline unsigned long micros() { return g_now; }
inline void delayMicroseconds(unsigned int us) { g_now += us; }
inline void pinMode(int, int) {}
inline void digitalWrite(int pin, int val) { if (g_pin[pin] != val) g_events.push_back({g_now, pin, val}); g_pin[pin] = val; }
inline void analogWrite(int pin, int val) { g_pin[pin] = val; }
struct FakeSerial {
  std::string in, out;
  void begin(unsigned long) {}
  int available() { return (int)in.size(); }
  int peek() { return in.empty() ? -1 : (unsigned char)in[0]; }
  int read() { if (in.empty()) return -1; int c = (unsigned char)in[0]; in.erase(0, 1); return c; }
  void print(const char *s) { out += s; }
  void print(char c) { out += c; }
  void print(long v) { out += std::to_string(v); }
  void print(int v) { out += std::to_string(v); }
  void print(unsigned v) { out += std::to_string(v); }
  void print(uint8_t v) { out += std::to_string((int)v); }
  template <typename T> void println(T v) { print(v); out += "\n"; }
};
extern FakeSerial Serial;
