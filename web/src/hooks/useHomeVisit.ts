import { useEffect, useRef, useState } from 'react'
import { startHomeVisit } from '@/api/client'

/** Starts or continues a home visit once per mount; its id once answered. */
export function useHomeVisit(): number | undefined {
  const [visitId, setVisitId] = useState<number>()
  const started = useRef(false)

  useEffect(() => {
    if (started.current) {
      return
    }
    started.current = true
    // Without a visit the home works as before, only nothing is recorded.
    startHomeVisit()
      .then((visit) => setVisitId(visit.id))
      .catch(() => {})
  }, [])

  return visitId
}
