import { useState, useEffect, useRef, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import './App.css';
import ServerAds from './components/ServerAds';
import NewsPanel from './components/NewsPanel';
import { GameSettings } from './components/Settings';
import SettingsPage from './pages/SettingsPage';

interface MinecraftVersion {
  id: string;
  name: string;
  installed: boolean;
  releaseDate: string;
  type: 'release' | 'snapshot' | 'beta' | 'alpha';
}

function App() {
  const [currentPage, setCurrentPage] = useState<'main' | 'settings'>('main');
  const [version, setVersion] = useState<string>('');
  const [username, setUsername] = useState<string>('');
  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [isCheckingVersions, setIsCheckingVersions] = useState<boolean>(true);
  const [isGameRunning, setIsGameRunning] = useState<boolean>(false);
  const [settings, setSettings] = useState<GameSettings>({
    memory: 2048,
    width: 1920,
    height: 1080,
    fullscreen: false
  });
  const [versions, setVersions] = useState<MinecraftVersion[]>([]);
  const [minecraftPath, setMinecraftPath] = useState<string>('');
  const [downloadProgress, setDownloadProgress] = useState<{ progress: number; file: string; message: string } | null>(null);
  const [customServerMode, setCustomServerMode] = useState<boolean>(false);
  const saveTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Используем ref для хранения актуальных значений
  const currentValuesRef = useRef({
    username: '',
    version: '',
    settings: {
      memory: 2048,
      width: 1920,
      height: 1080,
      fullscreen: false
    }
  });

  // Обновляем ref при изменении значений
  useEffect(() => {
    currentValuesRef.current = {
      username,
      version,
      settings
    };
  }, [username, version, settings]);

  useEffect(() => {
    loadAvailableVersions();
    loadSettings();

    let unlistenProgress: (() => void) | null = null;
    let unlistenStatus: (() => void) | null = null;

    // Подписываемся на события прогресса загрузки
    const setupEventListeners = async () => {
      unlistenProgress = await listen<{ file: string; progress: number; downloaded: number; total: number }>('download-progress', (event) => {
        setDownloadProgress(prev => ({
          progress: event.payload.progress,
          file: event.payload.file,
          message: prev?.message || `Скачивание ${event.payload.file}...`
        }));
      });

      unlistenStatus = await listen<{ status: string; message: string }>('install-status', (event) => {
        if (event.payload.status === 'completed') {
          setDownloadProgress(null);
        } else {
          setDownloadProgress(prev => ({
            progress: prev?.progress || 0,
            file: prev?.file || '',
            message: event.payload.message
          }));
        }
      });
    };

    setupEventListeners();

    // Очистка таймера при размонтировании компонента
    return () => {
      if (saveTimeoutRef.current) {
        clearTimeout(saveTimeoutRef.current);
      }
      if (unlistenProgress) unlistenProgress();
      if (unlistenStatus) unlistenStatus();
    };
  }, []);

  // Загрузка сохраненных настроек
  const loadSettings = async () => {
    try {
      const saved = await invoke<any>('load_launcher_settings');
      if (saved.username) {
        setUsername(saved.username);
      }
      if (saved.version) {
        setVersion(saved.version);
      }
      if (saved.customServerMode !== undefined) {
        setCustomServerMode(saved.customServerMode);
      }
      if (saved.settings) {
        let memory = saved.settings.memory || 2048;

        // Если память равна значению по умолчанию (2048), устанавливаем рекомендуемое значение
        if (memory === 2048) {
          try {
            const totalMemory = await invoke<number>('get_total_memory');
            if (totalMemory > 0) {
              const recommendedMemory = Math.floor(totalMemory * 0.55);
              const roundedMemory = Math.round(recommendedMemory / 256) * 256; // Округляем до 256 МБ
              memory = Math.max(1024, Math.min(roundedMemory, Math.floor(totalMemory * 0.8)));
            }
          } catch (error) {
            console.error('Ошибка при получении информации о памяти:', error);
          }
        }

        const newSettings = {
          memory: memory,
          width: saved.settings.width || 1920,
          height: saved.settings.height || 1080,
          fullscreen: saved.settings.fullscreen || false
        };

        setSettings(newSettings);

        // Сохраняем настройки с обновленным значением памяти, если оно было изменено
        if (memory !== (saved.settings.memory || 2048)) {
          // Используем setTimeout, чтобы состояние успело обновиться
          setTimeout(async () => {
            try {
              await invoke('save_launcher_settings', {
                username: saved.username || '',
                version: saved.version || '',
                memory: memory,
                width: newSettings.width,
                height: newSettings.height,
                fullscreen: newSettings.fullscreen
              });
            } catch (error) {
              console.error('Ошибка при сохранении настроек после загрузки:', error);
            }
          }, 100);
        }
      }
    } catch (error) {
      console.error('Ошибка при загрузке настроек:', error);
    }
  };

  // Сохранение настроек с актуальными значениями из ref
  const saveSettings = useCallback(async () => {
    try {
      const current = currentValuesRef.current;
      await invoke('save_launcher_settings', {
        username: current.username,
        version: current.version,
        memory: current.settings.memory,
        width: current.settings.width,
        height: current.settings.height,
        fullscreen: current.settings.fullscreen
      });
    } catch (error) {
      console.error('Ошибка при сохранении настроек:', error);
    }
  }, []);

  // Debounced сохранение настроек
  const debouncedSaveSettings = useCallback(() => {
    // Отменяем предыдущий таймер, если он существует
    if (saveTimeoutRef.current) {
      clearTimeout(saveTimeoutRef.current);
    }
    // Устанавливаем новый таймер
    saveTimeoutRef.current = setTimeout(() => {
      saveSettings();
      saveTimeoutRef.current = null;
    }, 300);
  }, [saveSettings]);

  // Отслеживание статуса игры
  useEffect(() => {
    if (!isGameRunning) return;

    const checkGameStatus = async () => {
      try {
        const running = await invoke<boolean>('is_minecraft_running');
        if (!running) {
          setIsGameRunning(false);
          setIsLoading(false);
        }
      } catch (error) {
        console.error('Ошибка при проверке статуса игры:', error);
      }
    };

    // Проверяем каждые 2 секунды
    const interval = setInterval(checkGameStatus, 2000);

    return () => clearInterval(interval);
  }, [isGameRunning]);

  // Загрузка доступных версий из API
  const loadAvailableVersions = async () => {
    try {
      setIsCheckingVersions(true);
      const availableVersionsData: any[] = await invoke('get_available_versions');

      // Преобразуем данные из API в формат MinecraftVersion
      const formattedVersions: MinecraftVersion[] = availableVersionsData.map((v: any) => ({
        id: v.id || '',
        name: v.id || '',
        installed: false,
        releaseDate: v.releaseTime || v.time || '',
        type: (v.type || 'release') as 'release' | 'snapshot' | 'beta' | 'alpha'
      }));

      setVersions(formattedVersions);

      // После загрузки версий проверяем установленные
      await checkInstalledVersions();
    } catch (error) {
      console.error('Ошибка при загрузке доступных версий:', error);
    } finally {
      setIsCheckingVersions(false);
    }
  };

  const checkInstalledVersions = async () => {
    try {
      // Убеждаемся что папка .minecraft существует
      const path = await invoke<string>('ensure_minecraft_dir');
      setMinecraftPath(path);

      // Получаем список установленных версий
      const installed: string[] = await invoke('get_installed_versions');

      // Обновляем статус установки для каждой версии
      setVersions(prev => prev.map(v => ({
        ...v,
        installed: installed.includes(v.id)
      })));
    } catch (error) {
      console.error('Ошибка при проверке установленных версий:', error);
    }
  };

  const selectedVersion = versions.find(v => v.id === version);
  const isInstalled = selectedVersion?.installed || false;

  const handleLaunch = async () => {
    if (!version || !username.trim()) {
      alert('Пожалуйста, заполните все поля');
      return;
    }

    if (!selectedVersion?.installed) {
      setIsLoading(true);
      setDownloadProgress({ progress: 0, file: '', message: 'Начало установки...' });
      console.log('Загрузка версии:', { version, username, settings, minecraftPath });

      try {
        // Проверяем что папка существует
        await invoke('ensure_minecraft_dir');

        // Устанавливаем версию через Minecraft API
        const result = await invoke<string>('install_minecraft_version', {
          version: version
        });

        console.log(result);

        // Перепроверяем установленные версии
        await checkInstalledVersions();

        setDownloadProgress(null);
        alert(`Версия ${version} успешно установлена в ${minecraftPath}`);
      } catch (error) {
        console.error('Ошибка при установке версии:', error);
        setDownloadProgress(null);
        alert('Ошибка при установке версии: ' + error);
      } finally {
        setIsLoading(false);
      }
    } else {
      setIsLoading(true);
      console.log('Запуск Minecraft:', { version, username, settings });

      try {
        const result = await invoke<string>('launch_minecraft', {
          version: version,
          username: username.trim(),
          memory: settings.memory,
          width: settings.width,
          height: settings.height,
          fullscreen: settings.fullscreen
        });

        console.log(result);

        // Даем процессу время запуститься, затем проверяем статус
        setTimeout(async () => {
          try {
            const running = await invoke<boolean>('is_minecraft_running');
            if (running) {
              setIsGameRunning(true);
              setIsLoading(false); // Игра запущена, убираем индикатор загрузки
            } else {
              setIsLoading(false);
            }
          } catch (error) {
            console.error('Ошибка при проверке статуса игры:', error);
            setIsLoading(false);
          }
        }, 1500);
      } catch (error) {
        console.error('Ошибка при запуске Minecraft:', error);
        alert('Ошибка при запуске игры: ' + error);
        setIsLoading(false);
        setIsGameRunning(false);
      }
    }
  };

  const handleSettingsChange = (newSettings: GameSettings) => {
    setSettings(newSettings);
    // Сохраняем настройки при изменении с debounce
    debouncedSaveSettings();
  };

  const openSettings = () => {
    setCurrentPage('settings');
  };

  const closeSettings = () => {
    setCurrentPage('main');
  };

  if (currentPage === 'settings') {
    return (
      <div className="app">
        <div className="app-container">
          <SettingsPage
            currentSettings={settings}
            onSettingsChange={handleSettingsChange}
            onBack={closeSettings}
          />
        </div>
      </div>
    );
  }

  return (
    <div className="app">
      <div className="app-container">
        {/* Верхняя панель с заголовком и настройками */}
        <header className="app-header">
          <h1 className="app-title">
            <span className="minecraft-icon">⛏️</span>
            Minecraft Launcher
          </h1>
          <div style={{ display: 'flex', gap: '10px', alignItems: 'center' }}>
            <label style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '0.85rem', color: 'rgba(255, 255, 255, 0.9)', cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={customServerMode}
                onChange={async (e) => {
                  const enabled = e.target.checked;
                  setCustomServerMode(enabled);
                  try {
                    await invoke('set_custom_server_mode', { enabled });
                    // Перезагружаем версии после переключения режима
                    await loadAvailableVersions();
                  } catch (error) {
                    console.error('Ошибка при переключении режима:', error);
                    setCustomServerMode(!enabled); // Откатываем изменение при ошибке
                  }
                }}
                style={{ cursor: 'pointer' }}
              />
              🎮 Кастомный сервер
            </label>
            <button className="settings-toggle" onClick={openSettings}>
              ⚙️ Настройки
            </button>
          </div>
        </header>

        {/* Основной контент */}
        <main className="main-content">
          <div className="content-grid">
            <ServerAds />
            <NewsPanel />
          </div>
        </main>

        {/* Нижняя панель с формой запуска */}
        <footer className="launch-panel">
          <div className="launch-form">
            <div className="form-row">
              <div className="form-field compact">
                <label htmlFor="username">👤 Имя:</label>
                <input
                  id="username"
                  type="text"
                  value={username}
                  onChange={(e) => {
                    setUsername(e.target.value);
                    // Сохраняем логин при изменении с debounce
                    debouncedSaveSettings();
                  }}
                  placeholder="Введите имя"
                  disabled={isLoading}
                  maxLength={16}
                />
              </div>

              <div className="form-field compact">
                <label htmlFor="version">🎮 Версия:</label>
                <select
                  id="version"
                  value={version}
                  onChange={(e) => {
                    setVersion(e.target.value);
                    // Сохраняем версию при изменении с debounce
                    debouncedSaveSettings();
                  }}
                  disabled={isLoading || isCheckingVersions}
                >
                  <option value="">
                    {isCheckingVersions ? 'Проверка версий...' : 'Выбрать...'}
                  </option>
                  {versions.map((v) => (
                    <option key={v.id} value={v.id}>
                      {v.name} {v.installed ? '✓' : ''}
                    </option>
                  ))}
                </select>
                {selectedVersion?.installed && (
                  <span className="version-status">✓</span>
                )}
              </div>

              <button
                className={`launch-btn ${isInstalled ? 'installed' : 'download'} ${isGameRunning ? 'running' : ''}`}
                onClick={handleLaunch}
                disabled={(isLoading || isGameRunning) || !version || !username.trim()}
              >
                {isGameRunning ? (
                  <>
                    <span className="btn-status">🟢</span>
                    Игра запущена
                  </>
                ) : isLoading ? (
                  <>
                    <span className="btn-spinner">⏳</span>
                    {selectedVersion?.installed ? 'Запуск...' : 'Загрузка...'}
                  </>
                ) : (
                  <>
                    {isInstalled ? '▶️ Играть' : '⬇️ Скачать'}
                  </>
                )}
              </button>
            </div>
            {downloadProgress && (
              <div className="download-progress-container">
                <div className="download-progress-info">
                  <span>{downloadProgress.message}</span>
                  <span>{downloadProgress.progress}%</span>
                </div>
                <div className="download-progress-bar">
                  <div
                    className="download-progress-fill"
                    style={{ width: `${downloadProgress.progress}%` }}
                  ></div>
                </div>
              </div>
            )}
          </div>
        </footer>
      </div>
    </div>
  );
}

export default App;
