import { useEffect, useRef, useState } from 'react'
import { Search, CornerDownLeft } from 'lucide-react'
import { matches } from '../search'
export type Command = {
  id: string
  label: string
  detail: string
  keywords: string
  run: () => void
}
export function Palette({
  commands,
  close,
}: {
  commands: Command[]
  close: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [query, setQuery] = useState(''),
    [index, setIndex] = useState(0)
  const list = commands.filter((c) =>
    matches(query, c.label + ' ' + c.detail + ' ' + c.keywords),
  )
  useEffect(() => {
    const element = dialog.current!
    element.showModal()
    return () => element.close()
  }, [])
  useEffect(() => {
    document
      .getElementById('command-' + index)
      ?.scrollIntoView({ block: 'nearest' })
  }, [index, query])
  function select(command?: Command) {
    if (command) {
      close()
      command.run()
    }
  }
  return (
    <dialog
      ref={dialog}
      onCancel={close}
      onClick={(e) => {
        if (e.target === dialog.current) close()
      }}
      aria-label="Command palette"
      onKeyDown={(e) => {
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          e.preventDefault()
          if (list.length)
            setIndex(
              (index + (e.key === 'ArrowDown' ? 1 : -1) + list.length) %
                list.length,
            )
        }
      }}
    >
      <div className="palette">
        <label className="palinput">
          <Search />
          <input
            autoFocus
            role="combobox"
            aria-label="Search commands"
            aria-autocomplete="list"
            aria-controls="command-list"
            aria-expanded
            aria-activedescendant={list[index] ? 'command-' + index : undefined}
            placeholder="Search tools and actions…"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              setIndex(0)
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault()
                select(list[index])
              }
            }}
          />
          <kbd>Esc</kbd>
        </label>
        <div id="command-list" role="listbox" aria-label="Commands">
          {list.map((c, i) => (
            <button
              key={c.id}
              id={'command-' + i}
              role="option"
              aria-selected={index === i}
              tabIndex={-1}
              onClick={() => select(c)}
            >
              <span>{c.label}</span>
              <small>{c.detail}</small>
            </button>
          ))}
        </div>
        {!list.length && <p>No matching commands.</p>}
        <footer>
          <span>↑ ↓ &nbsp; Navigate</span>
          <span>
            <CornerDownLeft size={12} /> Open
          </span>
        </footer>
      </div>
    </dialog>
  )
}
