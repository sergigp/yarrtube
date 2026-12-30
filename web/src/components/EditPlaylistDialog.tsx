import { useState, type FormEvent } from 'react'
import { movePlaylist, type UpdatePlaylistRequest } from '@/api/client'
import { useCategoriesShown } from '@/api/queries'
import type { PlaylistListItem } from '@/api/types'
import { intervalForm, intervalMinutes, type IntervalForm } from '@/lib/reconcileInterval'
import { useSourceCategoriesField } from '@/hooks/useSourceCategoriesField'
import { CategoryPicker } from './CategoryPicker'
import { LocationLine } from './LocationLine'
import { MoveSourceDialog } from './MoveSourceDialog'
import { ReconcileIntervalField } from './ReconcileIntervalField'
import { SourceAiSection } from './SourceAiSection'
import { ConfirmDialog } from './ConfirmDialog'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'

interface EditPlaylistDialogProps {
  playlist: PlaylistListItem
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Sends the changes; rejects to keep the dialog open with the error. */
  onSave: (changes: UpdatePlaylistRequest) => Promise<void>
}

export function EditPlaylistDialog({
  playlist,
  open,
  onOpenChange,
  onSave,
}: EditPlaylistDialogProps) {
  const [moving, setMoving] = useState(false)
  if (moving) {
    return (
      <MoveSourceDialog
        kind="playlist"
        name={playlist.name}
        currentPath={playlist.path}
        onMove={(path) => movePlaylist(playlist.id, path)}
        onClose={() => {
          setMoving(false)
          onOpenChange(false)
        }}
      />
    )
  }
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      {/* Focus the first setting, not the Location line's "Move…" above it. */}
      <DialogContent
        className="gap-5 p-6 sm:max-w-md"
        onOpenAutoFocus={(event) => {
          event.preventDefault()
          document.getElementById('edit-playlist-interval')?.focus()
        }}
      >
        <DialogTitle>Edit {playlist.name} settings</DialogTitle>
        <DialogDescription className="sr-only">
          Change how often {playlist.name} is checked for new videos.
        </DialogDescription>
        {/* The form unmounts with the dialog, so every open starts from the
            playlist's current settings. */}
        <EditPlaylistForm
          playlist={playlist}
          onSave={onSave}
          onClose={() => onOpenChange(false)}
          onMoveRequest={() => setMoving(true)}
        />
      </DialogContent>
    </Dialog>
  )
}

interface EditPlaylistFormProps {
  playlist: PlaylistListItem
  onSave: (changes: UpdatePlaylistRequest) => Promise<void>
  onClose: () => void
  /** Leaves the form unsaved for the move dialog. */
  onMoveRequest: () => void
}

function EditPlaylistForm({ playlist, onSave, onClose, onMoveRequest }: EditPlaylistFormProps) {
  const [interval, changeInterval] = useState<IntervalForm>(
    intervalForm(playlist.reconcile_interval_minutes),
  )
  const [summariesEnabled, setSummariesEnabled] = useState(playlist.summaries_enabled)
  const [categorizationEnabled, setCategorizationEnabled] = useState(playlist.categorization_enabled)

  const [keepRemovedVideos, setKeepRemovedVideos] = useState(playlist.keep_removed_videos)
  const [confirmingTurnOff, setConfirmingTurnOff] = useState(false)

  const [error, setError] = useState<Error | null>(null)
  const [submitting, setSubmitting] = useState(false)
  const categories = useSourceCategoriesField({ kind: 'playlist', id: playlist.id })
  const withCategories = useCategoriesShown()

  const changes = (): UpdatePlaylistRequest | null => {
    const minutes = intervalMinutes(interval)
    if (minutes === null) return null
    return {
      ...(minutes !== playlist.reconcile_interval_minutes && { reconcile_interval_minutes: minutes }),
      ...(summariesEnabled !== playlist.summaries_enabled && {
        summaries_enabled: summariesEnabled,
      }),
      ...(categorizationEnabled !== playlist.categorization_enabled && {
        categorization_enabled: categorizationEnabled,
      }),
      ...(keepRemovedVideos !== playlist.keep_removed_videos && {
        keep_removed_videos: keepRemovedVideos,
      }),
    }
  }

  /** Sends the changes and the categories, then closes; rejects with the failure. */
  const persist = async (settings: UpdatePlaylistRequest) => {
    if (Object.keys(settings).length > 0) {
      await onSave(settings)
    }
    await categories.save()
    onClose()
  }

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    const settings = changes()
    if (settings === null) return
    if (Object.keys(settings).length === 0 && !categories.changed) {
      onClose()
      return
    }
    if (playlist.keep_removed_videos && !keepRemovedVideos) {
      setConfirmingTurnOff(true)
      return
    }
    setSubmitting(true)
    setError(null)
    try {
      await persist(settings)
    } catch (err) {
      setError(err instanceof Error ? err : new Error(String(err)))
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <form className="flex min-w-0 flex-col gap-5" onSubmit={handleSubmit}>
      <LocationLine
        path={playlist.path}
        onMove={onMoveRequest}
        moveBlocked={playlist.work_in_progress}
      />
      <ReconcileIntervalField id="edit-playlist-interval" value={interval} onChange={changeInterval} />
      <SourceAiSection
        idPrefix="edit-playlist"
        summaries={{
          checked: summariesEnabled,
          onChange: setSummariesEnabled,
          enabledOnSource: playlist.summaries_enabled,
        }}
        categorization={{
          checked: categorizationEnabled,
          onChange: setCategorizationEnabled,
          enabledOnSource: playlist.categorization_enabled,
        }}
        onNavigateAway={onClose}
      />
      {withCategories && (
        <CategoryPicker value={categories.value} onChange={categories.onChange} />
      )}
      <div className="flex items-start gap-2">
        <input
          id="edit-playlist-keep-removed-videos"
          type="checkbox"
          className="mt-0.5 size-4 shrink-0 accent-primary"
          checked={keepRemovedVideos}
          onChange={(event) => setKeepRemovedVideos(event.target.checked)}
          aria-describedby="edit-playlist-keep-removed-videos-hint"
        />
        <div className="flex flex-col gap-1">
          <Label htmlFor="edit-playlist-keep-removed-videos">Keep videos removed from YouTube</Label>
          <p id="edit-playlist-keep-removed-videos-hint" className="text-xs text-muted-foreground">
            A downloaded video taken out of the YouTube playlist, deleted or made private stays
            here, marked Kept.
          </p>
        </div>
      </div>

      {error && <p className="text-sm text-destructive">{error.message}</p>}
      <Button type="submit" disabled={submitting} className="self-start">
        {submitting ? 'Saving…' : 'Save'}
      </Button>
      <ConfirmDialog
        open={confirmingTurnOff}
        onOpenChange={setConfirmingTurnOff}
        title="Stop keeping videos removed from YouTube?"
        description="Videos kept because they left the YouTube playlist, and are not favorites, will be deleted with their files at the next sync."
        confirmLabel="Turn off"
        pendingLabel="Turning off…"
        onConfirm={() => persist(changes() ?? {})}
      />
    </form>
  )
}
