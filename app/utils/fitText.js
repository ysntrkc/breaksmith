// Long texts get smaller letters until they fit. What is still too long can be scrolled.
const smallest = 0.4

const fitText = element => {
  const fit = () => {
    let scale = 1
    const apply = () => element.style.setProperty('--text-scale', scale)
    apply()
    while (element.scrollHeight > element.clientHeight && scale > smallest) {
      scale = Math.max(smallest, scale - 0.05)
      apply()
    }
  }
  fit()
  document.fonts?.ready.then(fit)
  // The rest of the page, like the clock next to the text, arrives later and takes some of the space.
  const observer = new window.ResizeObserver(fit)
  const { parentElement } = element
  for (const around of [parentElement, ...parentElement.children]) {
    if (around !== element) observer.observe(around)
  }
}

export default fitText
