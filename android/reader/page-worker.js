import {openPages, renderPage} from './pages.js';
self.onmessage = async ({data: {id, args}}) => {
  try {
    const result = args ? renderPage(...args) : await openPages();
    self.postMessage({id, result});
  } catch (error) { self.postMessage({id, error: error.message || 'Could not render note'}); }
};
