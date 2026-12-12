import type { NewForYouReason } from '@/api/types'

/** The line a "New for you" card explains itself with. */
export function reasonText(reason: NewForYouReason, sourceName: string): string {
  switch (reason.kind) {
    case 'high_affinity':
      return `You watch most of ${sourceName}'s videos`
    case 'fresh_from_followed':
      return `New from ${sourceName}, which you keep up with`
    case 'wildcard':
      return 'Something different'
  }
}
