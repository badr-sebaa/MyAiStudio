// Types miroirs des structures Rust (sérialisées en camelCase).

export interface ModelRef {
  provider: string;
  model: string;
}

export interface VisualSettings {
  provider: string;
  model: string;
  styleSuffix: string;
  negativePrompt: string;
  veoResolution: string;
  falInputTemplate: string;
  falDurations: string;
  imageQuality: string;
  localFolder: string;
  motion: boolean;
}

export interface VoiceSettings {
  /** elevenlabs | openai | voicestudio */
  provider: string;
  /** VoiceStudio : voix enregistrée, « default » ou voix intégrée au moteur. */
  voiceId: string;
  voiceName: string;
  /** VoiceStudio : moteur (vide = moteur actif de VoiceStudio). */
  modelId: string;
  stability: number;
  similarityBoost: number;
  style: number;
  speed: number;
  speakerBoost: boolean;
}

/** VoiceStudio : application de voix gratuite installée sur l'ordinateur. */
export interface VoiceStudioSettings {
  url: string;
  /** Voix de secours ElevenLabs si VoiceStudio n'est pas lancé. */
  fallback: boolean;
  fallbackVoiceId: string;
  fallbackVoiceName: string;
  /** Démarre l'application VoiceStudio en arrière-plan quand MyIAStudio en a besoin. */
  autoStart: boolean;
}

export interface SubtitleSettings {
  enabled: boolean;
  source: string;
  font: string;
  fontSize: number;
  primaryColor: string;
  highlightColor: string;
  outlineColor: string;
  outline: number;
  shadow: number;
  position: string;
  marginPercent: number;
  maxWords: number;
  maxChars: number;
  uppercase: boolean;
  karaoke: boolean;
  showOnScreenText: boolean;
}

export interface PublishingSettings {
  defaultHashtags: string;
  youtubeCategoryId: string;
  youtubePrivacy: string;
  youtubeShortsTag: boolean;
  aiDisclosure: boolean;
  madeForKids: boolean;
  tiktokMode: string;
  instagramShareToFeed: boolean;
  graphApiVersion: string;
}

export interface OAuthApps {
  googleClientId: string;
  tiktokClientKey: string;
  metaAppId: string;
  metaConfigId: string;
}

export interface AppSettings {
  outputDir: string;
  ffmpegPath: string;
  language: string;
  format: string;
  durationSec: number;
  fps: number;
  analysis: ModelRef;
  script: ModelRef;
  metadata: ModelRef;
  transcription: string;
  visuals: VisualSettings;
  voice: VoiceSettings;
  voicestudio: VoiceStudioSettings;
  subtitles: SubtitleSettings;
  musicPath: string;
  musicVolume: number;
  sceneConcurrency: number;
  maxParallelProjects: number;
  reviewScript: boolean;
  publishing: PublishingSettings;
  oauth: OAuthApps;
  minimizeToTray: boolean;
  /** Mode gratuit : seulement des services gratuits ou inclus dans un forfait. */
  freeOnly: boolean;
}

export interface ProjectConfig {
  language: string;
  format: string;
  durationSec: number;
  fps: number;
  script: ModelRef;
  metadata: ModelRef;
  visuals: VisualSettings;
  voice: VoiceSettings;
  subtitles: SubtitleSettings;
  musicPath: string;
  musicVolume: number;
  reviewScript: boolean;
  instructions: string;
  variation: number;
  variationCount: number;
}

export interface Metadata {
  title: string;
  description: string;
  hashtags: string[];
}

export type ProjectStatus = "draft" | "queued" | "running" | "review" | "done" | "error" | "cancelled";

export interface Project {
  id: string;
  styleId: string | null;
  title: string;
  topic: string;
  status: ProjectStatus;
  approved: boolean;
  /** Vidéo approuvée après l'aperçu (présente dans le Dashboard). */
  videoApprovedAt: number | null;
  config: ProjectConfig;
  metadata: Metadata | null;
  dir: string;
  outputPath: string | null;
  thumbnailPath: string | null;
  duration: number | null;
  error: string | null;
  createdAt: number;
  updatedAt: number;
}

export interface Step {
  step: "script" | "voice" | "visuals" | "subtitles" | "render";
  status: "pending" | "running" | "done" | "error" | "skipped";
  progress: number;
  message: string | null;
  updatedAt: number;
}

export interface Post {
  id: string;
  projectId: string;
  projectTitle: string;
  thumbnailPath: string | null;
  accountId: string;
  accountName: string;
  platform: Platform;
  title: string;
  caption: string;
  hashtags: string[];
  options: Record<string, unknown>;
  scheduledAt: number;
  status: PostStatus;
  externalId: string | null;
  externalUrl: string | null;
  error: string | null;
  attempts: number;
  createdAt: number;
  updatedAt: number;
}

export type PostStatus =
  | "scheduled"
  | "uploading"
  | "processing"
  | "published"
  | "platform_scheduled"
  | "draft_sent"
  | "failed"
  | "cancelled";

export interface PromptTemplate {
  kind: string;
  content: string;
  isDefault: boolean;
  defaultContent: string;
  variables: string[];
}

export interface ModelInfo {
  id: string;
  name: string;
}

export interface VoiceInfo {
  voiceId: string;
  name: string;
  category: string;
  description: string;
  previewUrl: string | null;
  labels: Record<string, string>;
}

export interface ElevenAccount {
  id: string;
  label: string;
  email: string;
  priority: number;
  enabled: boolean;
  status: "unknown" | "ok" | "exhausted" | "blocked" | "invalid" | "error";
  tier: string | null;
  characterCount: number;
  characterLimit: number;
  resetAt: number | null;
  lastError: string | null;
  lastCheckedAt: number | null;
  createdAt: number;
}

export type Platform = "youtube" | "tiktok" | "instagram";

export interface SocialAccount {
  id: string;
  platform: Platform;
  displayName: string;
  externalId: string;
  meta: Record<string, unknown>;
  tokenExpiresAt: number | null;
  status: "ok" | "expired" | "error";
  createdAt: number;
}

export interface SecretInfo {
  name: string;
  label: string;
  set: boolean;
  masked: string | null;
}

export interface FfmpegInfo {
  path: string;
  version: string;
  hasAss: boolean;
  source: string;
}

export interface AppInfo {
  version: string;
  os: string;
  dataDir: string;
  outputDir: string;
  vaultStorage: string;
  ffmpeg: FfmpegInfo | null;
  ffmpegError: string | null;
}

export interface PostInput {
  accountId: string;
  title: string;
  caption: string;
  hashtags: string[];
  options: Record<string, unknown>;
  scheduledAt: number;
}

export interface PostProgress {
  postId: string;
  progress: number;
  message: string;
}

export interface PostFinished {
  postId: string;
  status: PostStatus;
  message: string | null;
  url: string | null;
}

export interface LogEvent {
  projectId: string;
  level: string;
  message: string;
  ts: number;
}

// ───────────────────────────── Studio ─────────────────────────────

export interface Attachment {
  path: string;
  kind: "video" | "image" | "audio" | "text";
  name: string;
}

export interface PlanScene {
  narration: string;
  visualPrompt: string;
  searchQuery: string;
  onScreenText: string;
}

/** Plan de vidéo proposé par l'IA dans le chat. */
export interface Plan {
  title: string;
  description: string;
  hashtags: string[];
  format: string;
  duration: number;
  language: string;
  style: string;
  scenes: PlanScene[];
}

export interface ChatMessage {
  id: number;
  projectId: string;
  role: "user" | "assistant";
  content: string;
  attachments: Attachment[];
  plan: Plan | null;
  createdAt: number;
}

export interface StudioState {
  project: Project;
  messages: ChatMessage[];
  steps: Step[];
  running: boolean;
  sceneCount: number;
}

export interface Conversation {
  id: string;
  title: string;
  status: ProjectStatus;
  running: boolean;
  approved: boolean;
  thumbnailPath: string | null;
  updatedAt: number;
}

export interface ApprovedVideo extends Project {
  posts: Post[];
}

// ───────────────────────────── VoiceStudio ─────────────────────────────

export interface VsStatus {
  /** setup : VoiceStudio installé, première configuration à faire dans sa fenêtre. */
  state: "ready" | "starting" | "setup" | "offline" | "error";
  url: string;
  version: string | null;
  engine: string | null;
  device: string | null;
  message: string | null;
  /** L'application sur cet ordinateur (absent pour un VoiceStudio sur un autre ordinateur). */
  app: VsAppInfo | null;
}

export interface VsAppInfo {
  installed: boolean;
  /** Pourquoi VoiceStudio ne peut pas tourner ici (Mac Intel…). */
  unsupported: string | null;
  autoStart: boolean;
  installing: boolean;
}

/** Installation de VoiceStudio par MyIAStudio. */
export interface VsInstall {
  stage: "download" | "install" | "done" | "error" | "cancelled";
  version: string;
  received: number;
  total: number;
  message: string | null;
}

export interface VsEngine {
  id: string;
  name: string;
  available: boolean;
  reason: string | null;
  cloning: boolean;
  design: boolean;
  presets: string[];
  device: string | null;
}

export interface VsVoice {
  id: string;
  name: string;
  /** clone | design */
  kind: string;
  language: string | null;
  description: string;
}

export interface VsCatalog {
  status: VsStatus;
  engines: VsEngine[];
  voices: VsVoice[];
}

export interface VsArchetype {
  id: string;
  name: string;
  icon: string;
  useCase: string;
  gender: string | null;
  age: string | null;
  whisper: boolean;
  language: string;
  featured: boolean;
}

export interface VsArchetypePage {
  total: number;
  items: VsArchetype[];
}

export interface VsDesignChoice {
  gender: string;
  age: string;
  pitch: string;
  whisper: boolean;
  accent: string;
  /** Graine de l'essai écouté : la voix enregistrée sonne comme cet essai. */
  seed?: number | null;
}

export interface VsArchetypeQuery {
  q: string;
  gender: string;
  age: string;
  featured: boolean;
  offset: number;
}

// ───────────────────────────── Onglet VoiceStudio ─────────────────────────────

export interface VsSpeakRequest {
  text: string;
  /** default (voix par défaut du moteur) | profile (voix enregistrée) | preset (voix intégrée au moteur) */
  voiceKind: "default" | "profile" | "preset";
  voiceId: string;
  /** Vide : moteur actif de VoiceStudio. */
  engine: string;
  /** Code ISO ; vide : détection automatique. */
  language: string;
  speed: number;
  seed?: number | null;
  /** Description d'une voix à créer (essais de « Concevoir »). */
  instruct: string;
}

/** Un enregistrement de l'historique de VoiceStudio. */
export interface VsTake {
  id: string;
  text: string;
  mode: string;
  language: string | null;
  profileId: string | null;
  instruct: string | null;
  /** Fichier dans VoiceStudio. */
  audioPath: string;
  duration: number | null;
  seed: number | null;
  starred: boolean;
  createdAt: number | null;
}

export interface VsTranscriptLine {
  start: number;
  end: number;
  text: string;
  speaker: string | null;
}

export interface VsFileTranscript {
  text: string;
  lines: VsTranscriptLine[];
  language: string | null;
  duration: number | null;
  engine: string | null;
  warning: string | null;
}

/** Fichier produit par un outil (changeur de voix, effet sonore, nettoyage). */
export interface VsOutput {
  id: string | null;
  audioPath: string;
  videoPath: string | null;
  text: string | null;
  duration: number | null;
  note: string | null;
}

export interface VsSfxStatus {
  available: boolean;
  installed: boolean;
  supported: boolean;
  reason: string | null;
  reasonCode: string | null;
  minSeconds: number;
  maxSeconds: number;
  defaultSeconds: number;
  downloadBytes: number | null;
}

export interface VsBookImport {
  text: string;
  chapters: number;
}

export interface VsBookPlan {
  chapters: { title: string; chars: number }[];
  chars: number;
}

export interface VsBookRequest {
  title: string;
  author: string;
  text: string;
  /** Voix enregistrée ; vide : voix par défaut. */
  voiceId: string;
  language: string;
  format: "m4b" | "mp3";
  master: boolean;
}

export interface VsDubRequest {
  path: string;
  /** Langue du doublage (code ISO). */
  target: string;
  /** Langue parlée dans la vidéo ; vide : détection automatique. */
  source: string;
  /** Vide : la voix d'origine de chaque personne. */
  voiceId: string;
  translator: "ai" | "voicestudio";
  keepBackground: boolean;
  /** 0 : détection automatique. */
  speakers: number;
}

/** Travail long (livre audio, doublage) suivi en direct. */
export interface VsJob {
  id: string;
  kind: "book" | "dub";
  title: string;
  status: "running" | "done" | "error" | "cancelled";
  stage: string;
  progress: number | null;
  detail: string | null;
  /** Fichier produit, sur l'ordinateur. */
  output: string | null;
  error: string | null;
  notes: string[];
  startedAt: number;
  finishedAt: number | null;
}
