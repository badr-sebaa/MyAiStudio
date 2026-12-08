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
  /** elevenlabs | openai */
  provider: string;
  voiceId: string;
  voiceName: string;
  modelId: string;
  stability: number;
  similarityBoost: number;
  style: number;
  speed: number;
  speakerBoost: boolean;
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
  subtitles: SubtitleSettings;
  musicPath: string;
  musicVolume: number;
  sceneConcurrency: number;
  maxParallelProjects: number;
  reviewScript: boolean;
  publishing: PublishingSettings;
  oauth: OAuthApps;
  minimizeToTray: boolean;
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
