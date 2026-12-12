import type { Mood, MoodReason } from '@/api/types'

const MOOD_LINES: Record<Mood, string> = {
  listen: 'Good for listening',
  focus: 'Good for focusing',
}

/** The line a mood row card explains itself with. */
export function moodReasonText(reason: MoodReason, mood: Mood, sourceName: string): string {
  switch (reason.kind) {
    case 'topic_affinity':
      return `You often watch videos like this from ${sourceName}`
    case 'high_affinity':
      return `You watch most of ${sourceName}'s videos`
    case 'mood':
      return MOOD_LINES[mood]
  }
}
