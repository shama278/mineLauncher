import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { GameSettings } from '../components/Settings';
import './SettingsPage.css';

interface SettingsPageProps {
  currentSettings: GameSettings;
  onSettingsChange: (settings: GameSettings) => void;
  onBack: () => void;
}

export default function SettingsPage({ currentSettings, onSettingsChange, onBack }: SettingsPageProps) {
  const [settings, setSettings] = useState<GameSettings>(currentSettings);
  const [totalMemory, setTotalMemory] = useState<number | null>(null);
  const [isLoadingMemory, setIsLoadingMemory] = useState(true);
  const [memoryInput, setMemoryInput] = useState<string>(currentSettings.memory.toString());

  useEffect(() => {
    loadSystemMemory();
  }, []);

  useEffect(() => {
    setMemoryInput(settings.memory.toString());
  }, [settings.memory]);

  const loadSystemMemory = async () => {
    try {
      setIsLoadingMemory(true);
      const memoryMB = await invoke<number>('get_total_memory');
      setTotalMemory(memoryMB);

      // Если память не была установлена пользователем, устанавливаем 55% от общей
      if (settings.memory === 2048 && memoryMB > 0) {
        const recommendedMemory = Math.floor(memoryMB * 0.55);
        const roundedMemory = Math.round(recommendedMemory / 256) * 256; // Округляем до 256 МБ
        const newSettings = { ...settings, memory: Math.max(1024, Math.min(roundedMemory, Math.floor(memoryMB * 0.8))) };
        setSettings(newSettings);
        onSettingsChange(newSettings);
      }
    } catch (error) {
      console.error('Ошибка при получении информации о памяти:', error);
    } finally {
      setIsLoadingMemory(false);
    }
  };

  const handleChange = (key: keyof GameSettings, value: any) => {
    const newSettings = { ...settings, [key]: value };
    setSettings(newSettings);
    onSettingsChange(newSettings);
  };

  const handleMemorySliderChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = parseInt(e.target.value);
    if (!isNaN(value) && value >= 1024 && totalMemory && value <= Math.floor(totalMemory * 0.8)) {
      handleChange('memory', value);
    }
  };

  const handleMemoryInputChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    setMemoryInput(value);
  };

  const handleMemoryInputBlur = () => {
    const value = parseInt(memoryInput);
    if (!isNaN(value)) {
      const minMemory = 1024;
      const maxMemory = totalMemory ? Math.floor(totalMemory * 0.8) : 8192;
      const clampedValue = Math.max(minMemory, Math.min(value, maxMemory));
      const roundedValue = Math.round(clampedValue / 256) * 256; // Округляем до 256 МБ
      handleChange('memory', roundedValue);
    } else {
      setMemoryInput(settings.memory.toString());
    }
  };

  const minMemory = 1024;
  const maxMemory = totalMemory ? Math.floor(totalMemory * 0.8) : 8192;
  const recommendedMemory = totalMemory ? Math.floor(totalMemory * 0.55) : 2048;

  const resolutionOptions = [
    { width: 1920, height: 1080, label: '1920x1080 (Full HD)' },
    { width: 1600, height: 900, label: '1600x900' },
    { width: 1366, height: 768, label: '1366x768' },
    { width: 1280, height: 720, label: '1280x720 (HD)' },
    { width: 1024, height: 768, label: '1024x768' }
  ];

  return (
    <div className="settings-page">
      <header className="settings-page-header">
        <button className="back-button" onClick={onBack}>
          ← Назад
        </button>
        <h1>⚙️ Настройки</h1>
      </header>

      <div className="settings-page-content">
        <section className="settings-section">
          <h2>Система</h2>

          <div className="setting-item">
            <label htmlFor="memory">
              <div className="label-header">
                <span>Оперативная память (МБ)</span>
                <div className="memory-input-wrapper">
                  <input
                    type="number"
                    value={memoryInput}
                    onChange={handleMemoryInputChange}
                    onBlur={handleMemoryInputBlur}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        handleMemoryInputBlur();
                      }
                    }}
                    min={minMemory}
                    max={maxMemory}
                    step={256}
                    className="memory-input"
                    disabled={isLoadingMemory || !totalMemory}
                  />
                  <span className="memory-unit">МБ</span>
                </div>
              </div>
              {totalMemory && (
                <div className="memory-info">
                  <span className="total-memory">Всего памяти: {totalMemory} МБ</span>
                  <span className="recommended-memory">
                    Рекомендуется: {recommendedMemory} МБ (55%)
                  </span>
                </div>
              )}
              {isLoadingMemory && (
                <span className="loading-memory">Загрузка информации о памяти...</span>
              )}
            </label>
            <div className="slider-wrapper">
              <input
                type="range"
                id="memory-slider"
                min={minMemory}
                max={maxMemory}
                step={256}
                value={settings.memory}
                onChange={handleMemorySliderChange}
                className="memory-slider"
                disabled={isLoadingMemory || !totalMemory}
              />
              <div className="slider-labels">
                <span>{minMemory} МБ</span>
                <span>{maxMemory} МБ</span>
              </div>
            </div>
          </div>
        </section>

        <section className="settings-section">
          <h2>Графика</h2>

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
        </section>
      </div>
    </div>
  );
}
