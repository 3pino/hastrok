// The Lenovo pen says that its button was held only after the pen has touched the screen: 90 to 120 ms after
// on the tablet measured, and the line may be over by then. This says which touch such a signal is about.

/** A signal sooner after a touch than this is not about that touch, when the one before may be meant. */
const SOONEST = 50;
/** A signal later after a touch than this is about neither: it takes back nothing. */
export const LATEST = 300;

type Touch = { downAt: number };

/** `now` is the touch still on the screen, `ended` the one before it. Times are of the same clock, ms. */
export function signalled(signalAt: number, now: Touch | null, ended: Touch | null): 'now' | 'ended' | null {
  const about = (touch: Touch | null) =>
    touch !== null && signalAt >= touch.downAt && signalAt - touch.downAt <= LATEST;
  if (about(now) && (signalAt - now!.downAt >= SOONEST || !about(ended))) return 'now';
  return about(ended) ? 'ended' : null;
}
