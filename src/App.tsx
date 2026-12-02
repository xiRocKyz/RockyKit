import { lazy, Suspense, useEffect, useRef, useState } from 'react'
import {
  Activity,
  Bookmark,
  ChevronRight,
  CircleHelp,
  Clock3,
  Command as CommandIcon,
  LayoutGrid,
  Monitor,
  Settings2,
  X,
} from 'lucide-react'
import { tools, type Tool, indexOf } from './registry'
import { readSettings, storageKey, type Settings } from './settings'
import { Library } from './components/Library'
import { Palette, type Command } from './components/Palette'
import { Titlebar } from './components/Titlebar'
import brand from '../package.json'
const Preferences = lazy(() => import('./components/Preferences'))

const views = [
  { id: 'home', label: 'Workbench', icon: LayoutGrid },
  { id: 'pinned', label: 'Pinned tools', icon: Bookmark },
  { id: 'recent', label: 'Recently used', icon: Clock3 },
]

export default function App() {
  const [settings, setSettings] = useState(readSettings)
  const [history, setHistory] = useState({ items: ['home'], position: 0 })
  const page = history.items[history.position]
  const [tabs, setTabs] = useState<string[]>([])
  const [palette, setPalette] = useState(false),
    [tasks, setTasks] = useState(false)
  const [storageFailed, setStorageFailed] = useState(false)
  const main = useRef<HTMLElement>(null)
  const active = tools.find((tool) => tool.id === page)
  const title =
    active?.name || views.find((v) => v.id === page)?.label || 'Settings'

  useEffect(() => {
    const system = matchMedia('(prefers-color-scheme: dark)')
    function apply() {
      document.documentElement.dataset.theme =
        settings.theme === 'system'
          ? system.matches
            ? 'dark'
            : 'light'
          : settings.theme
      document.documentElement.dataset.motion = settings.motion
    }
    apply()
    system.addEventListener('change', apply)
    return () => system.removeEventListener('change', apply)
  }, [settings.theme, settings.motion])
  useEffect(() => {
    try {
      localStorage.setItem(storageKey, JSON.stringify(settings))
      setStorageFailed(false)
    } catch {
      setStorageFailed(true)
    }
  }, [settings])
  useEffect(() => {
    function shortcuts(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setPalette((value) => !value)
      }
      if (e.key === 'Escape') setTasks(false)
    }
    window.addEventListener('keydown', shortcuts)
    return () => window.removeEventListener('keydown', shortcuts)
  }, [])
  useEffect(() => {
    main.current?.focus({ preventScroll: true })
    main.current?.scrollTo(0, 0)
    if (!active) return
    setTabs((old) => (old.includes(active.id) ? old : [...old, active.id]))
    setSettings((old) => ({
      ...old,
      recent: [active.id, ...old.recent.filter((id) => id !== active.id)],
    }))
  }, [page, active])
  function go(id: string) {
    setTasks(false)
    if (id === page) return
    setHistory((old) => ({
      items: [...old.items.slice(0, old.position + 1), id],
      position: old.position + 1,
    }))
  }
  function step(delta: number) {
    setHistory((old) => ({ ...old, position: old.position + delta }))
  }
  function closeTab(id: string) {
    const remaining = tabs.filter((t) => t !== id)
    if (id === page) go(remaining.at(-1) || 'home')
    setTabs(remaining)
  }
  function change(patch: Partial<Settings>) {
    setSettings((s) => ({ ...s, ...patch }))
  }
  function pin(id: string) {
    setSettings((s) => ({
      ...s,
      pins: s.pins.includes(id)
        ? s.pins.filter((v) => v !== id)
        : [...s.pins, id],
    }))
  }
  const open = (tool: Tool) => go(tool.id)
  const ordered = [...tools].sort((a, b) => {
    const rank = (id: string) => {
      const i = settings.recent.indexOf(id)
      return i < 0 ? tools.length : i
    }
    return rank(a.id) - rank(b.id)
  })
  const commands: Command[] = [
    ...ordered.map((t) => ({
      id: t.id,
      label: t.name,
      detail: t.category,
      keywords: t.keywords,
      run: () => open(t),
    })),
    ...[...views, { id: 'settings', label: 'Settings' }].map((v) => ({
      ...v,
      detail: 'Navigation',
      keywords: 'workspace',
      run: () => go(v.id),
    })),
    ...(['light', 'dark', 'system'] as const).map((theme) => ({
      id: theme,
      label: 'Use ' + theme + ' theme',
      detail: 'Appearance',
      keywords: 'settings',
      run: () => change({ theme }),
    })),
    ...(active
      ? [
          {
            id: 'pin',
            label:
              (settings.pins.includes(active.id) ? 'Unpin ' : 'Pin ') +
              active.name,
            detail: 'Action',
            keywords: 'bookmark',
            run: () => pin(active.id),
          },
        ]
      : []),
  ]
  return (
    <div className={'shell ' + (settings.collapsed === null ? 'adaptive' : settings.collapsed ? 'collapsed' : '')}>
      <aside className="rail">
        <button
          className="brand"
          onClick={() => go('home')}
          title={brand.displayName}
        >
          <img alt="" src="/mark.svg" />
          <strong>{brand.displayName}</strong>
        </button>
        <span className="navheading">Workspace</span>
        <nav aria-label="Workspace">
          {views.map((v) => (
            <button
              key={v.id}
              onClick={() => go(v.id)}
              className={page === v.id ? 'current' : ''}
              aria-current={page === v.id ? 'page' : undefined}
              title={v.label}
            >
              <v.icon />
              <span>{v.label}</span>
              {v.id === 'pinned' && settings.pins.length > 0 && (
                <small>{settings.pins.length}</small>
              )}
            </button>
          ))}
        </nav>
        <div className="railbottom">
          <nav aria-label="Preferences">
            <button onClick={() => setPalette(true)} title="Command palette">
              <CommandIcon />
              <span>Command palette</span>
            </button>
            <button
              onClick={() => go('settings')}
              className={page === 'settings' ? 'current' : ''}
              title="Settings"
            >
              <Settings2 />
              <span>Settings</span>
            </button>
          </nav>
          <div className="version">
            <span className="online" /> <span>Local session</span>
            <code>v{brand.version}</code>
          </div>
        </div>
      </aside>
      <div className="desk">
        <Titlebar
          title={title}
          collapse={() => change({ collapsed: !(settings.collapsed ?? matchMedia('(max-width: 780px)').matches) })}
          search={() => setPalette(true)}
          back={history.position > 0 ? () => step(-1) : undefined}
          forward={
            history.position < history.items.length - 1
              ? () => step(1)
              : undefined
          }
        />
        {tabs.length > 0 && (
          <nav className="tabs" aria-label="Open tools">
            {tabs.map((id) => {
              const t = tools.find((t) => t.id === id)!
              return (
                <div className={id === page ? 'selected' : ''} key={id}>
                  <button onClick={() => go(id)}>
                    <t.icon />
                    {t.name}
                  </button>
                  <button
                    aria-label={'Close ' + t.name}
                    onClick={() => closeTab(id)}
                  >
                    <X />
                  </button>
                </div>
              )
            })}
          </nav>
        )}
        <main ref={main} tabIndex={-1}>
          {views.some((v) => v.id === page) && (
            <Library
              key={page}
              page={page}
              pins={settings.pins}
              recent={settings.recent}
              pin={pin}
              open={open}
            />
          )}
          {page === 'settings' && (
            <Suspense fallback={<p>Loading settings…</p>}>
              <Preferences settings={settings} change={change} />
            </Suspense>
          )}
          {tabs.map((id) => {
            const t = tools.find((t) => t.id === id)!
            return (
              <section
                key={id}
                hidden={page !== id}
                className="page toolpage enter"
              >
                <p className="eyebrow">
                  <i /> {t.category} <ChevronRight size={12} /> Instrument{' '}
                  {indexOf(t)}
                </p>
                <div className="sectionline">
                  <h1>{t.name}</h1>
                  <button
                    className="minor"
                    aria-pressed={settings.pins.includes(id)}
                    onClick={() => pin(id)}
                  >
                    <Bookmark />
                    {settings.pins.includes(id) ? 'Pinned' : 'Pin tool'}
                  </button>
                </div>
                <p className="intro">{t.description}</p>
                <Suspense fallback={<p role="status">Opening tool…</p>}>
                  <t.workspace />
                </Suspense>
                <div className="io">
                  <span>
                    Input <b>{t.input}</b>
                  </span>
                  <span>
                    Output <b>{t.output}</b>
                  </span>
                </div>
              </section>
            )
          })}
        </main>
        <footer className="status">
          <span>
            <Monitor /> On-device processing
          </span>
          {storageFailed && (
            <span role="status">
              <CircleHelp /> Preferences available for this session only
            </span>
          )}
          <button aria-expanded={tasks} onClick={() => setTasks(!tasks)}>
            <Activity /> Tasks <b>0</b>
          </button>
          {tasks && (
            <section className="taskpopover">
              <h3>Background tasks</h3>
              <p>No jobs running. These tools update instantly.</p>
            </section>
          )}
        </footer>
      </div>
      {palette && (
        <Palette commands={commands} close={() => setPalette(false)} />
      )}
    </div>
  )
}
