import type { Settings, Theme, Motion } from '../settings'
import { Field } from '../tools/Fields'
export default function Preferences({
  settings,
  change,
}: {
  settings: Settings
  change: (s: Partial<Settings>) => void
}) {
  return (
    <div className="page enter">
      <p className="eyebrow">
        <i /> Workspace preferences
      </p>
      <h1>Settings</h1>
      <div className="prefs">
        <h2>Appearance</h2>
        <Field label="Theme">
          <select
            aria-label="Theme"
            value={settings.theme}
            onChange={(e) => change({ theme: e.target.value as Theme })}
          >
            {['system', 'light', 'dark'].map((v) => (
              <option key={v} value={v}>
                {v}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Motion">
          <select
            aria-label="Motion"
            value={settings.motion}
            onChange={(e) => change({ motion: e.target.value as Motion })}
          >
            {['full', 'reduced', 'disabled'].map((v) => (
              <option key={v} value={v}>
                {v}
              </option>
            ))}
          </select>
        </Field>
        <h2>History</h2>
        <p>Only tool names are kept in your recent history.</p>
        <button
          className="minor"
          disabled={!settings.recent.length}
          onClick={() => change({ recent: [] })}
        >
          Clear recent tools ({settings.recent.length})
        </button>
      </div>
    </div>
  )
}
