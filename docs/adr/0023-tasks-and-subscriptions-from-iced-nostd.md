# 23. Tasks and subscriptions from iced-nostd

Date: 2026-12-15

## Status

Accepted

## Context

Until iced_nostd 0.2, `Program::update` returned nothing: applications fed
timers, sensors and network results to the `Instance` from their main loop,
and could not run widget operations from `update`. The on-screen keyboard
demo could not move the focus from the network field to the password on
Enter (ADR 0018).

iced_nostd 0.2 brings back upstream's `Task` and adds `Subscription`
without an executor or atomics (its ADR 0002): `Instance::update` polls
them, and timers use the frame clock.

## Decision

- Depend on iced_nostd 0.2 and port every `Program` to
  `update(&mut self, message) -> Task<Message>`.
- The renderer needs no changes: tasks and subscriptions live in the
  runtime, and the `Instance` main loop already calls `update` every
  iteration and feeds `time::set_now` (simulators use the `std` clock).
- The examples use the new features: the round thermostat simulates the
  room temperature with `time::every`, and the Wi-Fi demo focuses the
  password with `operation::focus` on Enter and runs a simulated
  connection with `Task::perform(time::sleep(..))`.
- Example tests that depend on time run without the `std` feature and
  drive the frame clock with `time::set_now`, each in its own test binary
  when other tests in that binary expect the clock to stay still.

## Consequences

- Applications are written like upstream iced 0.14, which makes ports and
  documentation easier to follow.
- Every `Program` implementation had to change (breaking for users of the
  previous iced_nostd).
- A timer tick redraws only what changed (the thermostat's room line
  resends 2 of 15 strips).
