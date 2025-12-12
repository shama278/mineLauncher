import { useState, useEffect } from 'react';
import './NewsPanel.css';

interface NewsItem {
  id: number;
  title: string;
  description: string;
  date: string;
  version?: string;
  type: 'update' | 'news' | 'event';
}

const mockNews: NewsItem[] = [
  {
    id: 1,
    title: 'Minecraft 1.20.4 Вышел!',
    description: 'Новая версия с улучшениями производительности и исправлениями багов',
    date: '2024-01-15',
    version: '1.20.4',
    type: 'update'
  },
  {
    id: 2,
    title: 'Обновление 1.20.3',
    description: 'Важные исправления безопасности и стабильности',
    date: '2024-01-10',
    version: '1.20.3',
    type: 'update'
  },
  {
    id: 3,
    title: 'Новый сезон событий',
    description: 'Присоединяйтесь к специальным событиям на серверах!',
    date: '2024-01-12',
    type: 'event'
  }
];

export default function NewsPanel() {
  const [news, setNews] = useState<NewsItem[]>(mockNews);

  const getTypeIcon = (type: string) => {
    switch (type) {
      case 'update': return '🆕';
      case 'event': return '🎉';
      default: return '📢';
    }
  };

  return (
    <div className="news-panel">
      <div className="news-header">
        <h3>📰 Новости и обновления</h3>
      </div>
      <div className="news-list">
        {news.map((item) => (
          <div key={item.id} className="news-item">
            <div className="news-icon">{getTypeIcon(item.type)}</div>
            <div className="news-content">
              <div className="news-title-row">
                <h4>{item.title}</h4>
                {item.version && (
                  <span className="news-version">{item.version}</span>
                )}
              </div>
              <p>{item.description}</p>
              <span className="news-date">{item.date}</span>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
