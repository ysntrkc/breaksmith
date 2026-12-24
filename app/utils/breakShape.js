// The app says in the address of the page how the break is shown.
const query = () => new URLSearchParams(window.location.search)

export const isInCorner = () => query().get('corner') === '1'

export const applyBreakShape = () => {
  document.documentElement.classList.toggle('in-corner', isInCorner())
  document.documentElement.classList.toggle('rounded', query().get('rounded') === '1')
}

const spotsToClick = () => {
  const spots = [...document.querySelectorAll('.actions > a:not(.hidden)')]
  const ideas = document.querySelector('.ideas')
  // The smallest letters were not small enough, so the text has to be scrolled.
  // Its links are left out then, because they would count below its edge too.
  if (ideas.scrollHeight > ideas.clientHeight) spots.push(ideas)
  else spots.push(...ideas.querySelectorAll('a'))
  return spots.flatMap(element => [...element.getClientRects()])
    .filter(({ width, height }) => width > 0 && height > 0)
    .map(({ x, y, width, height }) => [x, y, width, height])
}

// A break in a corner lets clicks through to the app below, except on what can be clicked.
// Returns a function that tells the app about changes.
export const createClickableSpots = () => {
  let known = null
  return () => {
    if (!isInCorner()) return
    const spots = spotsToClick()
    if (JSON.stringify(spots) === known) return
    known = JSON.stringify(spots)
    window.breaks.setClickable(spots)
  }
}
