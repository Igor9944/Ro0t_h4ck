const TOKEN_STORAGE_KEY = 'ro0t.console.token';
const TOKEN_PATTERN = /^[0-9a-f]{64}$/i;

export function normalizeToken(value: string | null | undefined): string | null {
  if (!value) {
    return null;
  }
  const trimmed = value.trim();
  return TOKEN_PATTERN.test(trimmed) ? trimmed.toLowerCase() : null;
}

export function parseTokenInput(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return null;
  }
  const direct = normalizeToken(trimmed);
  if (direct) {
    return direct;
  }
  try {
    const url = new URL(trimmed, window.location.origin);
    const hash = url.hash.replace(/^#/, '');
    if (!hash) {
      return null;
    }
    const params = new URLSearchParams(hash);
    return normalizeToken(params.get('ro0t_token'));
  } catch {
    return null;
  }
}

export function takeTokenFromLocation(): string | null {
  const hash = window.location.hash;
  if (!hash) {
    return null;
  }
  const params = new URLSearchParams(hash.replace(/^#/, ''));
  const token = normalizeToken(params.get('ro0t_token'));
  if (token) {
    window.history.replaceState(null, '', window.location.pathname + window.location.search);
  }
  return token;
}

export function readStoredToken(): string | null {
  try {
    return normalizeToken(window.sessionStorage.getItem(TOKEN_STORAGE_KEY));
  } catch {
    return null;
  }
}

export function storeToken(token: string): void {
  try {
    window.sessionStorage.setItem(TOKEN_STORAGE_KEY, token);
  } catch {
    // Stockage de session indisponible : le jeton reste uniquement en mémoire.
  }
}

export function clearStoredToken(): void {
  try {
    window.sessionStorage.removeItem(TOKEN_STORAGE_KEY);
  } catch {
    // Rien à nettoyer.
  }
}
