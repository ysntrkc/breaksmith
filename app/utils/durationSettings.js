const durationSettings = {
  miniBreakInterval: { unit: 'minute', milliseconds: 60000, min: 5, max: 180, step: 5 },
  miniBreakDuration: { unit: 'second', milliseconds: 1000, min: 5, max: 600, step: 5 },
  longBreakDuration: { unit: 'second', milliseconds: 1000, min: 10, max: 3600, step: 10 },
  longBreakInterval: { min: 2, max: 31, step: 1 }
}

function clamp ({ min, max }, value) {
  return Math.min(max, Math.max(min, value))
}

function snapToStep (setting, value) {
  return clamp(setting, Math.round(value / setting.step) * setting.step)
}

function nextStep (setting, value, direction) {
  const steps = value / setting.step
  return clamp(setting, (direction > 0 ? Math.floor(steps) + 1 : Math.ceil(steps) - 1) * setting.step)
}

// longBreakInterval is saved as the number of Mini breaks between Long breaks,
// but shown as "every nth break is a Long one"
function toShown (name, saved) {
  return name === 'longBreakInterval' ? saved + 1 : saved / durationSettings[name].milliseconds
}

function toSaved (name, shown) {
  return name === 'longBreakInterval' ? shown - 1 : shown * durationSettings[name].milliseconds
}

export { durationSettings, clamp, snapToStep, nextStep, toShown, toSaved }
