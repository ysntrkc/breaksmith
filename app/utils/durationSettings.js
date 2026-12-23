const durationSettings = {
  miniBreakInterval: { unit: 'minute', milliseconds: 60000, min: 5, max: 180, step: 5 },
  miniBreakDuration: { unit: 'second', milliseconds: 1000, min: 5, max: 600, step: 5 },
  longBreakDuration: { unit: 'second', milliseconds: 1000, min: 10, max: 3600, step: 10 }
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

export { durationSettings, snapToStep, nextStep }
