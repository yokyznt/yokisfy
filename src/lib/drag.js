import { getCurrentWindow } from '@tauri-apps/api/window'

const ZONES = '[data-tauri-drag-region], .top, .winbar, .fp-head, .now-head, .fx-stage, .fp, .side-top, .pb'
const BLOCK = 'button, a, input, textarea, select, label, summary, [role="button"], [role="slider"], [role="switch"], [contenteditable], .ly-line, .range, .menu, .qs, .top-search, .cover, .pb-open, .vol-wrap'

export function windowDrag(mobile) {
  if (mobile) return () => {}
  const win = getCurrentWindow()
  let last = 0
  const down = (e) => {
    if (e.button !== 0 || e.defaultPrevented) return
    const t = e.target
    if (!(t instanceof Element) || t.closest(BLOCK) || !t.closest(ZONES)) return
    if (window.getSelection()?.toString()) return
    const now = Date.now()
    if (now - last < 320) {
      last = 0
      win.toggleMaximize()
      return
    }
    last = now
    win.startDragging().catch(() => {})
  }
  window.addEventListener('mousedown', down)
  return () => window.removeEventListener('mousedown', down)
}
