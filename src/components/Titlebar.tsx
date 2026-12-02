import { useState } from 'react'
import {
  ChevronLeft,
  ChevronRight,
  Minus,
  Square,
  X,
  PanelLeft,
  Search,
} from 'lucide-react'
import { isTauri } from '@tauri-apps/api/core'

export function Titlebar({
  title,
  collapse,
  search,
  back,
  forward,
}: {
  title: string
  collapse: () => void
  search: () => void
  back: (() => void) | undefined
  forward: (() => void) | undefined
}) {
  const [error, setError] = useState('')
  async function control(action: 'minimize' | 'toggleMaximize' | 'close') {
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window')
      await getCurrentWindow()[action]()
    } catch {
      setError('Window action unavailable.')
    }
  }
  return (
    <header className="topbar" data-tauri-drag-region>
      <button aria-label="Toggle navigation" onClick={collapse}>
        <PanelLeft />
      </button>
      <div className="history">
        <button aria-label="Back" disabled={!back} onClick={back}>
          <ChevronLeft />
        </button>
        <button aria-label="Forward" disabled={!forward} onClick={forward}>
          <ChevronRight />
        </button>
      </div>
      <span className="crumb" data-tauri-drag-region>
        Workspace <b>/</b> {title}
      </span>
      <button title="Quick search" aria-keyshortcuts="Control+K" className="searchkey" onClick={search}>
        <Search />
        <span>Quick search</span>
        <kbd>Ctrl K</kbd>
      </button>
      {isTauri() && (
        <div className="windows">
          <button aria-label="Minimize" onClick={() => control('minimize')}>
            <Minus />
          </button>
          <button
            aria-label="Maximize or restore"
            onClick={() => control('toggleMaximize')}
          >
            <Square />
          </button>
          <button aria-label="Close window" onClick={() => control('close')}>
            <X />
          </button>
        </div>
      )}
      {error && <span role="alert">{error}</span>}
    </header>
  )
}
