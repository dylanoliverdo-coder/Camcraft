## #5941 - Viewport input owns its native gesture

**Chosen.** Direct touchscreen input owns the tap, one-finger orbit,
two-finger pan and pinch actions. The Orbit, Pan and Zoom toolbar tools stay
latched for physical mouse drags only. Raw touch events, not only the active
finger set, mark a frame as touch-owned. This includes a tap whose Start and
End events arrive in the same frame.

**Why.** Egui emits pointer-button events to emulate a mouse for touchscreen
input. The shell previously read those events as physical mouse input. A
latched Pan or Zoom tool could therefore replace the promised one-finger
orbit, and a tap could not pick. The native touch events distinguish the
source without changing camera math or document commands. The mouse tool
stays active for the next physical mouse drag.

**Considered and dropped.** Clearing the latched mouse tool on touch would
make the touch gesture correct, but it would silently change the next mouse
drag. Treating a one-finger drag as a normal mouse drag would still let Pan or
Zoom replace orbit. Reading only `any_touches()` would miss batched Start and
End events because egui has no active finger by the end of that frame.

**Cost to change later.** Small. A later pointer source must update
`viewport_touch::owns_input` and pin the same tap, orbit and mouse-return
contract. Camera pan, orbit and dolly laws stay shared.
