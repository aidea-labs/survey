import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './style.css';

function App() {
  return (
    <main>
      <h1>survey</h1>
      <p>A sandbox software platform for running experiments with AI participants.</p>
    </main>
  );
}

const root = document.getElementById('root');
if (root === null) {
  throw new Error('Root element not found');
}

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
