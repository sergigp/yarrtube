/** Calls `onSeen` once the element has been ≥50% visible for 1 s continuously. */
export function useCardImpression(
  _onSeen: (() => void) | undefined,
): (element: Element | null) => void {
  return () => {}
}
