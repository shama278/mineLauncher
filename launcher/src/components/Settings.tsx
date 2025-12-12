import { useState } from 'react';
import './Settings.css';

interface SettingsProps {
  onSettingsChange: (settings: GameSettings) => void;
}

export interface GameSettings {
  memory: number;
  width: number;
  height: number;
  fullscreen: boolean;
}

export default function Settings({ onSettingsChange }: SettingsProps) {
  const [isOpen, setIsOpen] = useState(false);
  const [settings, setSettings] = useState<GameSettings>({
    memory: 2048,
    width: 1920,
    height: 1080,
    fullscreen: false
  });

  const handleChange = (key: keyof GameSettings, value: any) => {
    const newSettings = { ...settings, [key]: value };
    setSettings(newSettings);
    onSettingsChange(newSettings);
  };

  const memoryOptions = [1024, 2048, 3072, 4096, 5120, 6144, 8192];
  const resolutionOptions = [
    { width: 1920, height: 1080, label: '1920x1080 (Full HD)' },
    { width: 1600, height: 900, label: '1600x900' },
    { width: 1366, height: 768, label: '1366x768' },
    { width: 1280, height: 720, label: '1280x720 (HD)' },
    { width: 1024, height: 768, label: '1024x768' }
  ];

  const currentResolutionLabel = resolutionOptions.find(
    r => r.width === settings.width && r.height === settings.height
  )?.label || `${settings.width}x${settings.height}`;

  return (
    <div className="settings-container">
      <button
        className="settings-toggle"
        onClick={() => setIsOpen(!isOpen)}
        aria-label="Открыть настройки"
      >
        ⚙️ Настройки
      </button>

      {isOpen && (
        <div className="settings-panel">
          <div className="settings-header">
            <h3>Настройки игры</h3>
            <button
              className="settings-close"
              onClick={() => setIsOpen(false)}
              aria-label="Закрыть настройки"
            >
              ✕
            </button>
          </div>

          <div className="settings-content">
            <div className="setting-item">
              <label htmlFor="memory">
                Оперативная память (МБ)
                <span className="setting-value">{settings.memory} МБ</span>
              </label>
              <select
                id="memory"
                value={settings.memory}
                onChange={(e) => handleChange('memory', parseInt(e.target.value))}
              >
                {memoryOptions.map(mem => (
                  <option key={mem} value={mem}>{mem} МБ</option>
                ))}
              </select>
            </div>

            <div className="setting-item">
              <label htmlFor="resolution">
                Разрешение экрана
              </label>
              <select
                id="resolution"
                value={`${settings.width}x${settings.height}`}
                onChange={(e) => {
                  const [width, height] = e.target.value.split('x').map(Number);
                  handleChange('width', width);
                  handleChange('height', height);
                }}
              >
                {resolutionOptions.map(res => (
                  <option key={`${res.width}x${res.height}`} value={`${res.width}x${res.height}`}>
                    {res.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="setting-item">
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={settings.fullscreen}
                  onChange={(e) => handleChange('fullscreen', e.target.checked)}
                />
                <span>Полноэкранный режим</span>
              </label>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
