import { Tooltip } from '@base-ui/react/tooltip';
import { createRoot } from 'react-dom/client';
import { Toaster } from 'sonner';
import { App } from './App';
import './styles.css';
import { applyTheme } from './theme';

applyTheme();

createRoot(document.getElementById('root')!).render(
  <Tooltip.Provider delay={500}>
    <App />
    <Toaster position="bottom-right" toastOptions={{ className: 'toast' }} />
  </Tooltip.Provider>,
);
