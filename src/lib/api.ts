// Accès au backend Rust. Hors de Tauri (aperçu dans un navigateur), un jeu de données
// de démonstration est utilisé à la place (voir mock.ts).

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppInfo,
  AppSettings,
  ApprovedVideo,
  Conversation,
  ElevenAccount,
  FfmpegInfo,
  ModelInfo,
  Post,
  PostInput,
  PromptTemplate,
  SecretInfo,
  SocialAccount,
  StudioState,
  VoiceInfo,
  VoiceSettings,
  VsArchetypePage,
  VsArchetypeQuery,
  VsBookImport,
  VsBookPlan,
  VsBookRequest,
  VsCatalog,
  VsDesignChoice,
  VsDubRequest,
  VsFileTranscript,
  VsJob,
  VsOutput,
  VsSfxStatus,
  VsSpeakRequest,
  VsStatus,
  VsInstall,
  VsTake,
  VsVoice,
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
  // Aperçu navigateur : seuls les médias de démonstration (https) sont affichables.
  if (!isTauri) return path.startsWith("https://") ? path : undefined;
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
  downloadFfmpeg: () => call<FfmpegInfo>("download_ffmpeg"),
  getSettings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => call<AppSettings>("save_settings", { settings }),
  listSecrets: () => call<SecretInfo[]>("list_secrets"),
  setSecret: (name: string, value: string) => call<void>("set_secret", { name, value }),
  testProvider: (provider: string) => call<string>("test_provider", { provider }),
  listModels: (provider: string, kind: string) => call<ModelInfo[]>("list_models", { provider, kind }),
  listPrompts: () => call<PromptTemplate[]>("list_prompts"),
  savePrompt: (kind: string, content: string) => call<void>("save_prompt", { kind, content }),
  resetPrompt: (kind: string) => call<void>("reset_prompt", { kind }),
  openPath: (path: string) => call<void>("open_path", { path }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),
  openUrl: (url: string) => call<void>("open_url", { url }),

  // Studio (chat → plan → vidéo → approbation)
  studioGet: (id: string) => call<StudioState>("studio_get", { id }),
  studioSend: (projectId: string | null, text: string, attachments: string[]) =>
    call<StudioState>("studio_send", { projectId, text, attachments }),
  studioGenerate: (id: string) => call<void>("studio_generate", { id }),
  studioRedo: (id: string, what: "voice" | "visuals") => call<void>("studio_redo", { id, what }),
  studioNewMetadata: (id: string) => call<StudioState>("studio_new_metadata", { id }),
  /** Version dans une autre langue : renvoie l'identifiant de la nouvelle conversation. */
  studioTranslate: (id: string, language: string) => call<string>("studio_translate", { id, language }),
  studioRecent: () => call<Conversation[]>("studio_recent"),
  setVideoApproved: (id: string, approved: boolean) => call<void>("set_video_approved", { id, approved }),
  approvedVideos: () => call<ApprovedVideo[]>("approved_videos"),

  // Projets
  cancelProject: (id: string) => call<boolean>("cancel_project", { id }),
  deleteProject: (id: string, deleteFiles: boolean) => call<void>("delete_project", { id, deleteFiles }),

  // ElevenLabs
  listEleven: () => call<ElevenAccount[]>("list_eleven_accounts"),
  addEleven: (label: string, email: string, apiKey: string) =>
    call<ElevenAccount>("add_eleven_account", { label, email, apiKey }),
  deleteEleven: (id: string) => call<void>("delete_eleven_account", { id }),
  listVoices: () => call<VoiceInfo[]>("list_voices"),

  // VoiceStudio (voix gratuites sur l'ordinateur)
  vsStatus: () => call<VsStatus>("voicestudio_status"),
  vsInstall: () => call<VsInstall>("voicestudio_install"),
  vsInstallCancel: () => call<void>("voicestudio_install_cancel"),
  vsInstallState: () => call<VsInstall | null>("voicestudio_install_state"),
  /** Ouvre l'application VoiceStudio avec sa fenêtre. */
  vsOpenApp: () => call<void>("voicestudio_open"),
  /** Démarre VoiceStudio en arrière-plan. */
  vsStartApp: () => call<void>("voicestudio_start"),
  vsCatalog: () => call<VsCatalog>("voicestudio_catalog"),
  vsClone: (name: string, path: string, transcript: string) => call<VsVoice>("voicestudio_clone", { name, path, transcript }),
  vsDesign: (name: string, choice: VsDesignChoice) => call<VsVoice>("voicestudio_design", { name, choice }),
  vsArchetypes: (query: VsArchetypeQuery) => call<VsArchetypePage>("voicestudio_archetypes", { query }),
  vsUseArchetype: (id: string, name: string) => call<VsVoice>("voicestudio_use_archetype", { id, name }),
  /** Extraits audio bruts (null dans l'aperçu navigateur). */
  vsArchetypePreview: (id: string) => call<ArrayBuffer | null>("voicestudio_archetype_preview", { id }),
  vsTry: (voice: VoiceSettings) => call<ArrayBuffer | null>("voicestudio_try", { voice }),
  vsRename: (id: string, name: string) => call<void>("voicestudio_rename", { id, name }),
  vsDelete: (id: string) => call<void>("voicestudio_delete", { id }),

  // Onglet VoiceStudio (usage seul, hors vidéo)
  vsSpeak: (request: VsSpeakRequest) => call<VsTake>("voicestudio_speak", { request }),
  vsHistory: () => call<VsTake[]>("voicestudio_history"),
  vsHistoryDelete: (id: string) => call<void>("voicestudio_history_delete", { id }),
  vsHistoryStar: (id: string, starred: boolean) => call<void>("voicestudio_history_star", { id, starred }),
  vsHistoryClear: () => call<void>("voicestudio_history_clear"),
  /** Fichier produit par VoiceStudio, en octets (null dans l'aperçu navigateur). */
  vsMedia: (path: string) => call<ArrayBuffer | null>("voicestudio_media", { path }),
  vsExport: (path: string, dest: string) => call<void>("voicestudio_export", { path, dest }),
  vsVoiceAudio: (id: string) => call<ArrayBuffer | null>("voicestudio_voice_audio", { id }),
  vsTranscribeFile: (path: string, options: { language: string; speakers: boolean }) =>
    call<VsFileTranscript>("voicestudio_transcribe_file", { path, options }),
  vsConvert: (path: string, profileId: string, keepDelivery: boolean) => call<VsOutput>("voicestudio_convert", { path, profileId, keepDelivery }),
  vsSfxStatus: () => call<VsSfxStatus>("voicestudio_sfx_status"),
  vsSfx: (prompt: string, duration: number, seed: number | null) => call<VsOutput>("voicestudio_sfx", { prompt, duration, seed }),
  vsClean: (path: string) => call<VsOutput>("voicestudio_clean", { path }),
  vsBookImport: (path: string) => call<VsBookImport>("voicestudio_book_import", { path }),
  vsBookPlan: (text: string) => call<VsBookPlan>("voicestudio_book_plan", { text }),
  vsBookStart: (request: VsBookRequest) => call<VsJob>("voicestudio_book_start", { request }),
  vsDubStart: (request: VsDubRequest) => call<VsJob>("voicestudio_dub_start", { request }),
  vsJobs: () => call<VsJob[]>("voicestudio_jobs"),
  vsJobCancel: (id: string) => call<boolean>("voicestudio_job_cancel", { id }),
  vsJobDismiss: (id: string) => call<void>("voicestudio_job_dismiss", { id }),
  /** Dossier des fichiers produits par l'onglet (créé au besoin). */
  vsFolder: () => call<string>("voicestudio_folder"),
  vsSaveText: (dest: string, text: string) => call<void>("voicestudio_save_text", { dest, text }),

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

/** Choix de l'endroit où enregistrer un fichier (dialogue système). */
export async function pickSavePath(opts: { defaultPath?: string; filters?: { name: string; extensions: string[] }[] }): Promise<string | null> {
  if (!isTauri) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return (await save({ defaultPath: opts.defaultPath, filters: opts.filters })) ?? null;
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

/** Fichiers déposés sur la fenêtre (glisser-déposer) : renvoie la fonction de désabonnement. */
export async function onFileDrop(handlers: { over: (v: boolean) => void; drop: (paths: string[]) => void }) {
  if (!isTauri) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "enter" || p.type === "over") handlers.over(true);
    else if (p.type === "leave") handlers.over(false);
    else if (p.type === "drop") {
      handlers.over(false);
      handlers.drop(p.paths);
    }
  });
}
