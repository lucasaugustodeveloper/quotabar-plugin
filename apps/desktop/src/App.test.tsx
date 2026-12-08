import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { App } from './App';

describe('optional dashboard scaffold', () => {
  it('identifies the QuotaBar dashboard without fabricating quota data', () => {
    const markup = renderToStaticMarkup(<App />);

    expect(markup).toContain('<h1>QuotaBar</h1>');
    expect(markup).toContain('Dashboard opcional; aguardando o daemon.');
    expect(markup).not.toContain('%');
  });
});
