import { createRoot } from 'react-dom/client';
import './index.css';
import { App } from './App';
import { ConsoleProvider } from './context/ConsoleContext';
import { RouterProvider } from './lib/router';

const container = document.getElementById('root');
if (!container) {
  throw new Error('Élément #root introuvable dans index.html');
}

createRoot(container).render(
  <ConsoleProvider>
    <RouterProvider>
      <App />
    </RouterProvider>
  </ConsoleProvider>,
);
