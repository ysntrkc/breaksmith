// Above this many milliseconds the bar jumps to the right place, a smaller difference cannot be seen.
const MAX_DRIFT = 100

// Fills the bar evenly over the break. The web view moves it at the refresh rate of the
// screen without running any script, so a busy page does not make it stutter.
function createBreakProgress (element, started, duration) {
  const isMotionReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  const seconds = Math.max(1, Math.ceil(duration / 1000))
  const passed = () => Math.min(Date.now() - started, duration)
  const animation = element.animate(
    { transform: ['scaleX(0)', 'scaleX(1)'] },
    { duration, fill: 'both', easing: isMotionReduced ? `steps(${seconds})` : 'linear' }
  )
  animation.currentTime = passed()
  let isChecking = false
  let hasDrifted = false
  let isFinished = false

  const check = () => {
    isChecking = false
    if (isFinished) return
    // The first frame after a busy moment still tells an old time, so one look is not enough.
    const hadDrifted = hasDrifted
    hasDrifted = Math.abs(animation.currentTime - passed()) > MAX_DRIFT
    if (hasDrifted && hadDrifted) animation.currentTime = passed()
  }

  return {
    // The animation's clock may stop while the computer sleeps, the break's does not.
    // A hidden window has no frames, it is checked when it shows again.
    sync () {
      if (isChecking) return
      isChecking = true
      window.requestAnimationFrame(check)
    },
    finish () {
      isFinished = true
      animation.finish()
    }
  }
}

export default createBreakProgress
