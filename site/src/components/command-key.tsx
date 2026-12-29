/** Cmd on a Mac, Ctrl elsewhere. `styles.css` shows the right one. */
export function CommandKey() {
  return (
    <>
      <span data-key="command">Cmd</span>
      <span data-key="control">Ctrl</span>
    </>
  )
}
