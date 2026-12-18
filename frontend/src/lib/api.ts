import { z } from 'zod';

const download = z.object({
  id: z.string(),
  url: z.string(),
  site: z.string(),
  engine: z.string(),
  status: z.enum(['queued', 'running', 'paused', 'failed', 'done']),
  title: z.string().nullable(),
  kind: z.string().nullable(),
  received: z.number(),
  total: z.number().nullable(),
  files_done: z.number(),
  speed: z.number(),
  eta: z.number().nullable(),
  error_kind: z.string().nullable(),
  error: z.string().nullable(),
  created_at: z.number(),
  finished_at: z.number().nullable(),
  files: z.array(z.object({ path: z.string(), size: z.number() }))
});

export type Download = z.infer<typeof download>;

const cookieSite = z.object({ domain: z.string(), updated_at: z.number() });
export type CookieSite = z.infer<typeof cookieSite>;

/** A refused request, with the server's sentence for the user. */
export class ApiError extends Error {}

async function request<T>(path: string, schema: z.ZodType<T> | null, init?: RequestInit): Promise<T> {
  const json = typeof init?.body === 'string' && init.body.startsWith('{');
  const response = await fetch(path, { ...init, headers: json ? { 'Content-Type': 'application/json' } : undefined });
  if (!response.ok) {
    const body: unknown = await response.json().catch(() => null);
    const parsed = z.object({ error: z.string() }).safeParse(body);
    throw new ApiError(parsed.success ? parsed.data.error : `HTTP ${response.status}`);
  }
  if (!schema) return undefined as T;
  return schema.parse(await response.json());
}

export const api = {
  downloads: () => request('/api/downloads', z.array(download)),
  add: (url: string) => request('/api/downloads', download, { method: 'POST', body: JSON.stringify({ url }) }),
  pause: (id: string) => request(`/api/downloads/${id}/pause`, download, { method: 'POST' }),
  resume: (id: string) => request(`/api/downloads/${id}/resume`, download, { method: 'POST' }),
  remove: (id: string) => request(`/api/downloads/${id}`, null, { method: 'DELETE' }),
  cookies: () => request('/api/cookies', z.array(cookieSite)),
  /** Sends a cookies.txt file; returns the sites it held. Their cookies
   *  replace the stored ones; other sites keep theirs. */
  importCookies: (text: string) => request('/api/cookies', z.array(z.string()), { method: 'PUT', body: text }),
  deleteCookie: (domain: string) => request(`/api/cookies/${encodeURIComponent(domain)}`, null, { method: 'DELETE' }),
  deleteAllCookies: () => request('/api/cookies', null, { method: 'DELETE' })
};

export const fileUrl = (id: string, index: number) => `/api/downloads/${id}/files/${index}`;
export const thumbnailUrl = (id: string) => `/api/downloads/${id}/thumbnail`;
