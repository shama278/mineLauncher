import { useState, useEffect } from 'react';
import './ServerAds.css';

interface ServerAd {
  id: number;
  name: string;
  description: string;
  image: string;
  players: number;
  maxPlayers: number;
  version: string;
}

const mockServers: ServerAd[] = [
  {
    id: 1,
    name: 'SkyBlock Paradise',
    description: 'Уникальный SkyBlock с квестами и событиями!',
    image: 'skyblock', // Используем ключ для CSS класса
    players: 1245,
    maxPlayers: 2000,
    version: '1.20.1'
  },
  {
    id: 2,
    name: 'Survival Kingdom',
    description: 'Классический Survival режим с экономикой!',
    image: 'survival', // Используем ключ для CSS класса
    players: 892,
    maxPlayers: 1500,
    version: '1.19.4'
  },
  {
    id: 3,
    name: 'Creative Build',
    description: 'Твори без ограничений в Creative режиме!',
    image: 'creative', // Используем ключ для CSS класса
    players: 456,
    maxPlayers: 800,
    version: '1.18.2'
  }
];

export default function ServerAds() {
  const [currentIndex, setCurrentIndex] = useState(0);

  useEffect(() => {
    const interval = setInterval(() => {
      setCurrentIndex((prev) => (prev + 1) % mockServers.length);
    }, 5000);
    return () => clearInterval(interval);
  }, []);

  const currentServer = mockServers[currentIndex];

  return (
    <div className="server-ads">
      <div className="server-ads-header">
        <h3>📡 Рекомендуемые серверы</h3>
      </div>
      <div className="server-ad-card">
        <div
          className={`server-ad-image server-ad-image-${currentServer.image}`}
        >
          <div className="server-ad-overlay">
            <h4>{currentServer.name}</h4>
            <p>{currentServer.description}</p>
            <div className="server-ad-stats">
              <span>👥 {currentServer.players}/{currentServer.maxPlayers}</span>
              <span>🎮 {currentServer.version}</span>
            </div>
          </div>
        </div>
        <div className="server-ad-indicators">
          {mockServers.map((_, index) => (
            <button
              key={index}
              className={`indicator ${index === currentIndex ? 'active' : ''}`}
              onClick={() => setCurrentIndex(index)}
              aria-label={`Показать сервер ${index + 1}`}
            />
          ))}
        </div>
      </div>
    </div>
  );
}
