/** What the settings section shows. */
export interface ScrobbleView {
  configured: boolean
  user: string | null
  error: string | null
  queued: number
  /** Next retry (ms since epoch) while backing off, else null. */
  retryAt: number | null
  sent: number
}
