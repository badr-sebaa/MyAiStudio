// Accès au backend Rust. Hors de Tauri (aperçu dans un navigateur), un jeu de données
// de démonstration est utilisé à la place (voir mock.ts).

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppInfo,
  AppSettings,
  Dashboard,
  ElevenAccount,
  FfmpegInfo,
  FileKind,
  Metadata,
  ModelInfo,
  NewVideoInput,
  Post,
  PostInput,
  Project,
  ProjectConfig,
  ProjectDetail,
  ProjectSummary,
  PromptTemplate,
  Scene,
  SceneInput,
  SecretInfo,
  SocialAccount,
  Style,
  VoiceInfo,
} from "./types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) {
    const { mockInvoke } = await import("./mock");
    return mockInvoke(cmd, args) as Promise<T>;
  }
  return invoke<T>(cmd, args);
}

/** Message lisible pour une erreur renvoyée par le backend. */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

/** URL affichable d'un fichier local (vidéo, image, audio). */
export function fileUrl(path: string | null | undefined, bust?: number): string | undefined {
  if (!path) return undefined;
  if (!isTauri) return undefined;
  const url = convertFileSrc(path);
  return bust ? `${url}?v=${bust}` : url;
}

export async function on<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri) return () => {};
  return listen<T>(event, (e) => handler(e.payload));
}

export const api = {
  // Application
  appInfo: () => call<AppInfo>("app_info"),
  detectFfmpeg: () => call<FfmpegInfo>("detect_ffmpeg"),
  downloadFfmpeg: () => call<FfmpegInfo>("download_ffmpeg"),
  getSettings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => call<AppSettings>("save_settings", { settings }),
  listSecrets: () => call<SecretInfo[]>("list_secrets"),
  setSecret: (name: string, value: string) => call<void>("set_secret", { name, value }),
  deleteSecret: (name: string) => call<void>("delete_secret", { name }),
  testProvider: (provider: string) => call<string>("test_provider", { provider }),
  listModels: (provider: string, kind: string) => call<ModelInfo[]>("list_models", { provider, kind }),
  configuredProviders: () => call<string[]>("configured_providers"),
  listPrompts: () => call<PromptTemplate[]>("list_prompts"),
  savePrompt: (kind: string, content: string) => call<void>("save_prompt", { kind, content }),
  resetPrompt: (kind: string) => call<void>("reset_prompt", { kind }),
  openPath: (path: string) => call<void>("open_path", { path }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),
  openUrl: (url: string) => call<void>("open_url", { url }),
  dashboard: () => call<Dashboard>("dashboard"),

  // Projets
  createProjects: (input: NewVideoInput) => call<string[]>("create_projects", { input }),
  listProjects: () => call<ProjectSummary[]>("list_projects"),
  projectDetail: (id: string) => call<ProjectDetail>("get_project_detail", { id }),
  startProject: (id: string) => call<void>("start_project", { id }),
  cancelProject: (id: string) => call<boolean>("cancel_project", { id }),
  approveScript: (id: string) => call<void>("approve_script", { id }),
  updateScenes: (id: string, scenes: SceneInput[]) => call<Scene[]>("update_scenes", { id, scenes }),
  updateMetadata: (id: string, metadata: Metadata) => call<void>("update_project_metadata", { id, metadata }),
  regenerateMetadata: (id: string) => call<Metadata>("regenerate_metadata", { id }),
  updateProjectConfig: (id: string, config: ProjectConfig) => call<void>("update_project_config", { id, config }),
  regenerateScene: (id: string, idx: number, what: "voice" | "visual", start: boolean) =>
    call<void>("regenerate_scene", { id, idx, what, start }),
  regenerateStep: (id: string, step: string, start: boolean) => call<void>("regenerate_step", { id, step, start }),
  duplicateProject: (id: string, start: boolean) => call<string>("duplicate_project", { id, start }),
  deleteProject: (id: string, deleteFiles: boolean) => call<void>("delete_project", { id, deleteFiles }),
  publishableProjects: () => call<Project[]>("publishable_projects"),

  // Styles
  listStyles: () => call<Style[]>("list_styles"),
  saveStyle: (style: Style) => call<Style>("save_style", { style }),
  deleteStyle: (id: string) => call<void>("delete_style", { id }),
  analyzeStyle: (id: string) => call<string>("analyze_style", { id }),
  classifyFiles: (paths: string[]) => call<FileKind[]>("classify_files", { paths }),

  // ElevenLabs
  listEleven: () => call<ElevenAccount[]>("list_eleven_accounts"),
  addEleven: (label: string, email: string, apiKey: string) =>
    call<ElevenAccount>("add_eleven_account", { label, email, apiKey }),
  updateEleven: (id: string, label: string, email: string, enabled: boolean, apiKey: string | null) =>
    call<ElevenAccount>("update_eleven_account", { id, label, email, enabled, apiKey }),
  recheckEleven: (id: string) => call<ElevenAccount>("recheck_eleven_account", { id }),
  deleteEleven: (id: string) => call<void>("delete_eleven_account", { id }),
  refreshEleven: () => call<ElevenAccount[]>("refresh_eleven_accounts"),
  reorderEleven: (ids: string[]) => call<ElevenAccount[]>("reorder_eleven_accounts", { ids }),
  listVoices: () => call<VoiceInfo[]>("list_voices"),
  listVoiceModels: () => call<ModelInfo[]>("list_voice_models"),

  // Réseaux sociaux
  listSocial: () => call<SocialAccount[]>("list_social_accounts"),
  connectSocial: (platform: string) => call<SocialAccount[]>("connect_social", { platform }),
  connectInstagramToken: (token: string) => call<SocialAccount[]>("connect_instagram_token", { token }),
  checkSocial: (id: string) => call<SocialAccount>("check_social_account", { id }),
  disconnectSocial: (id: string) => call<void>("disconnect_social", { id }),
  listPosts: () => call<Post[]>("list_posts"),
  schedulePosts: (projectId: string, posts: PostInput[]) => call<Post[]>("schedule_posts", { projectId, posts }),
  updatePost: (id: string, input: PostInput) => call<Post>("update_post", { id, input }),
  cancelPost: (id: string) => call<void>("cancel_post", { id }),
  publishPostNow: (id: string) => call<void>("publish_post_now", { id }),
  deletePost: (id: string) => call<void>("delete_post", { id }),
};

/** Sélecteurs de fichiers natifs (dialogue système). */
export async function pickFiles(opts: { multiple?: boolean; filters?: { name: string; extensions: string[] }[] }) {
  if (!isTauri) return [] as string[];
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ multiple: opts.multiple ?? false, filters: opts.filters, directory: false });
  if (!r) return [];
  return Array.isArray(r) ? r : [r];
}

export async function pickFolder(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false });
  return typeof r === "string" ? r : null;
}

export async function setAutostart(enabled: boolean) {
  if (!isTauri) return;
  const m = await import("@tauri-apps/plugin-autostart");
  if (enabled) await m.enable();
  else await m.disable();
}

export async function getAutostart(): Promise<boolean> {
  if (!isTauri) return false;
  const m = await import("@tauri-apps/plugin-autostart");
  return m.isEnabled();
}
