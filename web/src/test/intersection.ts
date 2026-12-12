// jsdom has no layout, so no IntersectionObserver: this one reports what a
// test says is in view.
const observers = new Set<IntersectionObserverStub>()

export class IntersectionObserverStub {
  private readonly elements = new Set<Element>()

  constructor(
    private readonly callback: IntersectionObserverCallback,
    readonly options?: IntersectionObserverInit,
  ) {
    observers.add(this)
  }

  observe(element: Element): void {
    this.elements.add(element)
  }

  unobserve(element: Element): void {
    this.elements.delete(element)
  }

  disconnect(): void {
    this.elements.clear()
    observers.delete(this)
  }

  report(element: Element, ratio: number): void {
    if (!this.elements.has(element)) {
      return
    }
    const entry = { target: element, isIntersecting: ratio > 0, intersectionRatio: ratio }
    this.callback(
      [entry as IntersectionObserverEntry],
      this as unknown as IntersectionObserver,
    )
  }
}

/** Scrolls `element` fully into view. */
export function showElement(element: Element): void {
  observers.forEach((observer) => observer.report(element, 1))
}

/** Scrolls `element` out of view. */
export function hideElement(element: Element): void {
  observers.forEach((observer) => observer.report(element, 0))
}

export function resetIntersections(): void {
  observers.clear()
}
