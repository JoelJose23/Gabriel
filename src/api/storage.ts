import { API_BASE, apiGet, apiPost, apiPut } from './client';
import type { StoredSession } from '../types/api';

export interface StoragePaths {
  llm_dir: string;
  image_dir: string;
  tts_dir: string;
}

export interface ImageArtifactMeta {
  id: string;
  filename: string;
  prompt: string;
  model: string;
  width: number;
  height: number;
  created_at: number;
  file_path: string;
  url: string;
}

export interface TtsArtifactMeta {
  id: string;
  filename: string;
  text: string;
  voice: string;
  model: string;
  speed: number;
  created_at: number;
  file_path: string;
  url: string;
}

export const getStoragePaths = () => apiGet<StoragePaths>('/v1/storage/paths');

export const updateStoragePaths = (paths: Partial<StoragePaths>) =>
  apiPut<StoragePaths>('/v1/storage/paths', paths);

// LLM Blobs
export const listLlmBlobs = () => apiGet<StoredSession[]>('/v1/storage/llm');
export const saveLlmBlob = (session: StoredSession) =>
  apiPost<{ ok: boolean; id: string; file_path: string }>('/v1/storage/llm', session);
export async function deleteLlmBlob(id: string): Promise<void> {
  await fetch(`${API_BASE}/v1/storage/llm/${encodeURIComponent(id)}`, { method: 'DELETE' });
}

// Images
export const listImageArtifacts = () => apiGet<ImageArtifactMeta[]>('/v1/storage/images');
export const resolveStorageUrl = (relativeUrl: string) => `${API_BASE}${relativeUrl}`;
export async function deleteImageArtifact(id: string): Promise<void> {
  await fetch(`${API_BASE}/v1/storage/images/${encodeURIComponent(id)}`, { method: 'DELETE' });
}

// TTS
export const listTtsArtifacts = () => apiGet<TtsArtifactMeta[]>('/v1/storage/tts');
export async function deleteTtsArtifact(id: string): Promise<void> {
  await fetch(`${API_BASE}/v1/storage/tts/${encodeURIComponent(id)}`, { method: 'DELETE' });
}
