// Données de démonstration utilisées quand l'interface tourne dans un simple navigateur
// (aperçu / développement de l'UI). Dans l'application, tout passe par Rust.

import type {
  AppSettings,
  ApprovedVideo,
  ChatMessage,
  Conversation,
  ElevenAccount,
  Plan,
  Post,
  Project,
  PromptTemplate,
  SocialAccount,
  Step,
  StudioState,
  VsArchetype,
  VsBookRequest,
  VsCatalog,
  VsDubRequest,
  VsInstall,
  VsJob,
  VsSfxStatus,
  VsSpeakRequest,
  VsStatus,
  VsTake,
  VsTranscriptLine,
  VsVoice,
} from "./types";

const now = Math.floor(Date.now() / 1000);
const H = 3600;

// VoiceStudio : « ?vs=… » dans l'adresse montre les autres états : starting, setup, offline (ne démarre pas tout seul),
// manual (démarrage automatique coupé), notinstalled, installerror, intel, error, remote.
const vsState = (typeof location !== "undefined" && new URLSearchParams(location.search).get("vs")) || "ready";

// Mode gratuit : « ?free=off » montre des réglages payants, mode gratuit coupé.
const paidDemo = typeof location !== "undefined" && new URLSearchParams(location.search).get("free") === "off";

/** Médias de démonstration (servis uniquement par les scripts de capture d'écran). */
const DEMO = "https://demo.myiastudio.local";

const settings: AppSettings = {
  outputDir: "",
  ffmpegPath: "",
  language: "français",
  format: "9:16",
  durationSec: 45,
  fps: 30,
  analysis: { provider: "gemini", model: "gemini-flash-latest" },
  script: paidDemo ? { provider: "anthropic", model: "claude-sonnet-5-5" } : { provider: "gemini", model: "gemini-flash-latest" },
  metadata: paidDemo ? { provider: "anthropic", model: "claude-sonnet-5-5" } : { provider: "gemini", model: "gemini-flash-latest" },
  transcription: paidDemo ? "openai" : "gemini",
  visuals: {
    provider: paidDemo ? "gemini_image" : "pexels",
    model: paidDemo ? "gemini-2.5-flash-image" : "",
    styleSuffix: "cinematic lighting, highly detailed, vertical composition",
    negativePrompt: "text, watermark, logo, subtitles, blurry, distorted",
    veoResolution: "720p",
    falInputTemplate: '{"prompt": "{{prompt}}", "aspect_ratio": "{{aspect_ratio}}", "duration": "{{duration}}"}',
    falDurations: "5,10",
    imageQuality: "medium",
    localFolder: "",
    motion: true,
  },
  voice: {
    provider: "elevenlabs",
    voiceId: "JBFqnCBsd6RMkjVDRZzb",
    voiceName: "George",
    modelId: "eleven_multilingual_v2",
    stability: 0.45,
    similarityBoost: 0.8,
    style: 0.15,
    speed: 1.05,
    speakerBoost: true,
  },
  voicestudio: {
    url: vsState === "remote" ? "http://192.168.1.20:3900" : "http://127.0.0.1:3900",
    fallback: true,
    fallbackVoiceId: "JBFqnCBsd6RMkjVDRZzb",
    fallbackVoiceName: "George",
    autoStart: vsState !== "manual",
  },
  subtitles: {
    enabled: true,
    source: "alignment",
    font: "Poppins ExtraBold",
    fontSize: 78,
    primaryColor: "#FFFFFF",
    highlightColor: "#FFE135",
    outlineColor: "#000000",
    outline: 5,
    shadow: 1,
    position: "bottom",
    marginPercent: 24,
    maxWords: 3,
    maxChars: 24,
    uppercase: true,
    karaoke: true,
    showOnScreenText: true,
  },
  musicPath: "",
  musicVolume: 0.12,
  sceneConcurrency: 2,
  maxParallelProjects: 1,
  reviewScript: false,
  publishing: {
    defaultHashtags: "#shorts",
    youtubeCategoryId: "22",
    youtubePrivacy: "public",
    youtubeShortsTag: true,
    aiDisclosure: true,
    madeForKids: false,
    tiktokMode: "direct",
    instagramShareToFeed: true,
    graphApiVersion: "v24.0",
  },
  oauth: { googleClientId: "1234-demo.apps.googleusercontent.com", tiktokClientKey: "awdemo7k2x9p", metaAppId: "", metaConfigId: "" },
  minimizeToTray: true,
  freeOnly: !paidDemo,
};

/** Même règle que `free.rs` : chaque choix payant cède la place à un choix gratuit. */
function makeFree(s: AppSettings) {
  for (const k of ["script", "metadata", "analysis"] as const) if (s[k].provider !== "gemini") s[k] = { provider: "gemini", model: "gemini-flash-latest" };
  if (!["gemini", "voicestudio", "none"].includes(s.transcription)) s.transcription = "gemini";
  if (!["pexels", "local"].includes(s.visuals.provider)) s.visuals = { ...s.visuals, provider: "pexels", model: "" };
  if (!["elevenlabs", "voicestudio"].includes(s.voice.provider))
    s.voice = { ...s.voice, provider: "elevenlabs", modelId: "eleven_multilingual_v2", voiceId: "JBFqnCBsd6RMkjVDRZzb", voiceName: "George", speed: 1.05 };
  if (!["alignment", "voicestudio"].includes(s.subtitles.source)) s.subtitles = { ...s.subtitles, source: "alignment" };
}

const STEPS: Step["step"][] = ["script", "voice", "visuals", "subtitles", "render"];

function steps(state: "plan" | "running" | "done"): Step[] {
  return STEPS.map((step, i) => {
    let status: Step["status"] = "done";
    let progress = 1;
    let message: string | null = null;
    if (state === "plan") {
      status = i === 0 ? "done" : "pending";
      progress = i === 0 ? 1 : 0;
    } else if (state === "running") {
      status = i < 2 ? "done" : i === 2 ? "running" : "pending";
      progress = i < 2 ? 1 : i === 2 ? 0.6 : 0;
      message = i === 2 ? "4/7 scènes" : null;
    }
    return { step, status, progress, message, updatedAt: now };
  });
}

function project(id: string, title: string, status: Project["status"], ago: number, extra: Partial<Project> = {}): Project {
  return {
    id,
    styleId: null,
    title,
    topic: title,
    status,
    approved: status !== "draft",
    videoApprovedAt: null,
    config: {
      language: "français",
      format: "9:16",
      durationSec: 45,
      fps: 30,
      script: settings.script,
      metadata: settings.metadata,
      visuals: settings.visuals,
      voice: settings.voice,
      subtitles: settings.subtitles,
      musicPath: "",
      musicVolume: 0.12,
      reviewScript: false,
      instructions: "",
      variation: 1,
      variationCount: 1,
    },
    metadata: null,
    dir: `/Vidéos/MyIAStudio/${id}`,
    outputPath: status === "done" ? `${DEMO}/${id}.mp4` : null,
    thumbnailPath: status === "done" ? `${DEMO}/${id}.jpg` : null,
    duration: status === "done" ? 44.6 : null,
    error: null,
    createdAt: now - ago,
    updatedAt: now - ago + 600,
    ...extra,
  };
}

const pyramides: Plan = {
  title: "Le secret des pyramides que personne ne t'a dit",
  description:
    "Comment des ouvriers ont-ils déplacé des blocs de 2 tonnes sans roue ? La réponse est plus simple (et plus folle) que tu crois. Abonne-toi pour la suite de la série !",
  hashtags: ["#histoire", "#egypte", "#pyramides", "#lesaviezvous", "#culture", "#archeologie", "#shorts"],
  format: "9:16",
  duration: 45,
  language: "français",
  style: "Rythme rapide, plans serrés, lumière dorée, ton mystérieux.",
  scenes: [
    "Il y a 4500 ans, des ouvriers ont déplacé des blocs de deux tonnes... sans la moindre roue.",
    "Pendant des siècles, on a cru à des esclaves. Les archéologues ont découvert l'inverse.",
    "Près des pyramides, un village entier : boulangeries, brasseries, et même des médecins.",
    "Ils étaient payés en pain et en bière, environ quatre litres par jour.",
    "Leur secret ? Mouiller le sable devant les traîneaux pour diviser l'effort par deux.",
    "Une simple peinture murale l'a prouvé, et des physiciens l'ont confirmé en 2014.",
    "Abonne-toi : demain, la vraie raison de leur orientation parfaite.",
  ].map((narration, i) => ({
    narration,
    visualPrompt: "Ancient Egyptian workers pulling a massive limestone block on a wooden sledge, golden hour, cinematic",
    searchQuery: "egypt pyramids workers",
    onScreenText: i === 0 ? "SANS ROUE ?!" : "",
  })),
};

const pieuvres: Plan = {
  ...pyramides,
  title: "5 faits fous sur les pieuvres",
  description: "Trois cœurs, du sang bleu et neuf cerveaux : la pieuvre est l'animal le plus étrange de l'océan. Lequel t'a le plus surpris ?",
  hashtags: ["#pieuvre", "#ocean", "#animaux", "#science", "#lesaviezvous", "#shorts"],
  scenes: pyramides.scenes.slice(0, 6),
};

const projects: Project[] = [
  project("p1", pyramides.title, "done", 0.4 * H, {
    metadata: { title: pyramides.title, description: pyramides.description, hashtags: pyramides.hashtags },
  }),
  project("p2", pieuvres.title, "running", 1.2 * H, {
    metadata: { title: pieuvres.title, description: pieuvres.description, hashtags: pieuvres.hashtags },
  }),
  project("p3", "Pourquoi le ciel est bleu ?", "draft", 3 * H),
  project("p4", "L'incroyable histoire du Titanic", "done", 26 * H, {
    videoApprovedAt: now - 20 * H,
    metadata: {
      title: "L'incroyable histoire du Titanic",
      description: "Le Titanic aurait-il pu être sauvé ? Trois détails que les films ne racontent jamais.",
      hashtags: ["#titanic", "#histoire", "#shorts"],
    },
  }),
  project("p5", "Le café, bon ou mauvais pour la santé ?", "done", 50 * H, {
    videoApprovedAt: now - 44 * H,
    config: { ...project("x", "", "done", 0).config, format: "16:9" },
    metadata: {
      title: "Le café, bon ou mauvais pour la santé ?",
      description: "Ce que dit vraiment la science sur ta tasse du matin, en moins d'une minute.",
      hashtags: ["#cafe", "#sante", "#science"],
    },
  }),
  project("p6", "3 astuces pour mieux dormir", "done", 80 * H, {
    videoApprovedAt: now - 70 * H,
    metadata: {
      title: "3 astuces pour mieux dormir",
      description: "Testées et approuvées : endors-toi plus vite dès ce soir.",
      hashtags: ["#sommeil", "#astuces", "#bienetre"],
    },
  }),
];

const accounts: SocialAccount[] = [
  { id: "a1", platform: "youtube", displayName: "Histoires Express", externalId: "UC1", meta: {}, tokenExpiresAt: now + H, status: "ok", createdAt: now - 900 * H },
  { id: "a2", platform: "tiktok", displayName: "histoires.express", externalId: "tt1", meta: { username: "histoires.express" }, tokenExpiresAt: now + 20 * H, status: "ok", createdAt: now - 800 * H },
];

function post(id: string, acc: SocialAccount, status: Post["status"], at: number, projectId: string): Post {
  const p = projects.find((x) => x.id === projectId)!;
  return {
    id,
    projectId,
    projectTitle: p.title,
    thumbnailPath: p.thumbnailPath,
    accountId: acc.id,
    accountName: acc.displayName,
    platform: acc.platform,
    title: p.title,
    caption: p.metadata?.description ?? "",
    hashtags: p.metadata?.hashtags ?? [],
    options: {},
    scheduledAt: at,
    status,
    externalId: status === "published" ? "abc" : null,
    externalUrl: status === "published" ? "https://www.youtube.com/shorts/abc" : null,
    error: status === "failed" ? "TikTok : limite quotidienne de publications atteinte" : null,
    attempts: status === "failed" ? 1 : 0,
    createdAt: now - 30 * H,
    updatedAt: now - 2 * H,
  };
}

const posts: Post[] = [
  post("x1", accounts[0], "published", now - 18 * H, "p4"),
  post("x2", accounts[1], "scheduled", now + 5 * H, "p4"),
  post("x3", accounts[0], "platform_scheduled", now + 26 * H, "p5"),
  post("x4", accounts[1], "failed", now - 40 * H, "p6"),
  post("x5", accounts[0], "published", now - 60 * H, "p6"),
];

const eleven: ElevenAccount[] = [
  { id: "e1", label: "Compte principal", email: "", priority: 0, enabled: true, status: "ok", tier: "free", characterCount: 3120, characterLimit: 10000, resetAt: now + 12 * 24 * H, lastError: null, lastCheckedAt: now - H, createdAt: now },
  { id: "e2", label: "Compte 2", email: "", priority: 1, enabled: true, status: "exhausted", tier: "free", characterCount: 10000, characterLimit: 10000, resetAt: now + 3 * 24 * H, lastError: "Quota de caractères épuisé", lastCheckedAt: now - H, createdAt: now },
];

let msgId = 100;
function msg(projectId: string, role: ChatMessage["role"], content: string, ago: number, extra: Partial<ChatMessage> = {}): ChatMessage {
  return { id: ++msgId, projectId, role, content, attachments: [], plan: null, createdAt: now - ago, ...extra };
}

const conversations: Record<string, ChatMessage[]> = {
  p1: [
    msg("p1", "user", "Fais-moi une vidéo TikTok de 45 secondes sur un secret des pyramides, style mystérieux comme cette vidéo.", 30 * 60, {
      attachments: [{ path: `${DEMO}/exemple.mp4`, kind: "video", name: "exemple-style.mp4" }],
    }),
    msg("p1", "assistant", "J'ai gardé le rythme rapide et la lumière dorée de ta vidéo d'exemple. Voici un plan en 7 scènes qui commence par un hook fort.", 29 * 60, {
      plan: { ...pyramides, title: "Les pyramides : le secret enfin révélé" },
    }),
    msg("p1", "user", "Le titre est un peu plat, rends-le plus accrocheur. Et ajoute #archeologie.", 26 * 60),
    msg("p1", "assistant", "C'est fait : nouveau titre plus intrigant, et #archeologie a rejoint les hashtags. Le script ne change pas.", 25 * 60, {
      plan: pyramides,
    }),
  ],
  p2: [
    msg("p2", "user", "Une vidéo sur des faits étonnants sur les pieuvres", 80 * 60),
    msg("p2", "assistant", "Bonne idée ! Voici 6 scènes avec un fait choc par scène et une question finale pour faire réagir en commentaire.", 79 * 60, {
      plan: pieuvres,
    }),
  ],
  p3: [
    msg("p3", "user", "Pourquoi le ciel est bleu ?", 3 * H),
    msg("p3", "assistant", "Avec plaisir ! Pour quel réseau veux-tu cette vidéo (TikTok, YouTube Shorts ou une vidéo YouTube classique), et sur quel ton : humour ou explication scientifique ?", 3 * H - 60),
  ],
};

const stepState: Record<string, "plan" | "running" | "done"> = { p1: "done", p2: "running", p3: "plan", p4: "done", p5: "done", p6: "done" };

function studio(id: string): StudioState {
  const p = projects.find((x) => x.id === id) ?? projects[0];
  const msgs = conversations[p.id] ?? [];
  return {
    project: p,
    messages: msgs,
    steps: steps(stepState[p.id] ?? "plan"),
    running: p.status === "running",
    sceneCount: [...msgs].reverse().find((m) => m.plan)?.plan?.scenes.length ?? 0,
  };
}

const prompts: PromptTemplate[] = ["chat", "script", "analysis", "metadata"].map((kind) => ({
  kind,
  content: `(Instructions « ${kind} » — aperçu navigateur)`,
  isDefault: true,
  defaultContent: "",
  variables: kind === "chat" ? ["language", "duration", "word_budget", "format"] : ["language"],
}));

const delay = <T,>(v: T, ms = 120) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), ms));

const vsVoices: VsVoice[] = [
  { id: "a3f9c2e1b7d04f6e8a2c", name: "Ma voix", kind: "clone", language: "French", description: "" },
  { id: "c81d4e7f2a9b40c3b5e6", name: "Conteuse douce", kind: "design", language: "Auto", description: "female, middle-aged, low pitch" },
];
/** VoiceStudio simulé : change avec l'installation, « Ouvrir VoiceStudio » et « Démarrer VoiceStudio ». */
const vsSim = { state: vsState, readyAt: 0, install: null as VsInstall | null, installStart: 0 };
const vsInstallRunning = () => vsSim.install?.stage === "download" || vsSim.install?.stage === "install";

/** Avancement simulé : 6 s de téléchargement, 3 s d'installation. */
function vsInstallNow(): VsInstall | null {
  const i = vsSim.install;
  if (!i || !vsInstallRunning()) return i;
  const t = (Date.now() - vsSim.installStart) / 1000;
  const total = 182_400_000;
  if (t < 6) vsSim.install = { ...i, version: "0.5.10", total, received: Math.round((total * t) / 6) };
  else if (vsState === "installerror")
    vsSim.install = {
      ...i,
      stage: "error",
      received: total,
      total,
      message: "Le fichier téléchargé ne correspond pas à celui publié par VoiceStudio : installation arrêtée.",
    };
  else if (t < 9) vsSim.install = { ...i, stage: "install", received: total, total };
  else {
    vsSim.install = {
      ...i,
      stage: "done",
      received: total,
      total,
      message: "VoiceStudio est installé. Sa fenêtre s'ouvre : termine sa configuration (une seule fois). Ensuite, MyIAStudio le démarre tout seul.",
    };
    vsSim.state = "setup";
  }
  return vsSim.install;
}

/** « Ouvrir » ou « Démarrer » : VoiceStudio démarre, puis est prêt quelques secondes plus tard. */
function vsLaunch() {
  if (vsSim.state === "notinstalled" || vsSim.state === "installerror" || vsSim.state === "intel") throw "VoiceStudio n'est pas installé sur cet ordinateur.";
  if (vsSim.state !== "ready") {
    vsSim.state = "starting";
    vsSim.readyAt = Date.now() + 5000;
  }
}

function vsStatus(): VsStatus {
  vsInstallNow();
  if (vsSim.state === "starting" && vsSim.readyAt && Date.now() >= vsSim.readyAt) vsSim.state = "ready";
  const url = "http://127.0.0.1:3900";
  const app = { installed: true, unsupported: null, autoStart: vsState !== "manual", installing: vsInstallRunning() };
  const off = { url, version: null, engine: null, device: null, app };
  switch (vsSim.state) {
    case "ready":
      return { state: "ready", url, version: "0.5.10", engine: "omnivoice", device: "cuda", message: null, app };
    case "starting":
      return { ...off, state: "starting", version: "0.5.10", message: vsSim.readyAt ? "VoiceStudio démarre…" : "VoiceStudio prépare ses composants…" };
    case "setup":
      return {
        ...off,
        state: "setup",
        message:
          "VoiceStudio est installé, mais sa configuration n'est pas terminée. Ouvre-le une fois pour choisir tes options et télécharger un moteur de voix : ensuite, MyIAStudio le démarre tout seul.",
      };
    case "manual":
      return { ...off, state: "offline", message: "VoiceStudio est installé, mais pas lancé." };
    case "notinstalled":
    case "installerror":
      return { ...off, state: "offline", message: "VoiceStudio n'est pas installé sur cet ordinateur.", app: { ...app, installed: false } };
    case "intel":
      return {
        ...off,
        state: "offline",
        message: "VoiceStudio n'est pas lancé sur cet ordinateur.",
        app: {
          ...app,
          installed: false,
          unsupported:
            "VoiceStudio demande un Mac avec puce Apple (M1 ou plus récent) : sur un Mac Intel, il ne sait pas fabriquer les voix. Garde ElevenLabs ou OpenAI pour la voix.",
        },
      };
    case "error":
      return { ...off, state: "error", message: "VoiceStudio n'a pas pu démarrer son moteur de voix. Ouvre-le pour voir ce qui bloque." };
    case "remote":
      return { ...off, state: "offline", url: "http://192.168.1.20:3900", message: "VoiceStudio n'est pas lancé sur cet ordinateur.", app: null };
    default:
      return { ...off, state: "offline", message: "VoiceStudio ne démarre pas tout seul. Ouvre-le une fois pour voir ce qui bloque." };
  }
}

const vsCatalogOf = (status: VsStatus, ready = status.state === "ready"): VsCatalog => ({
  status,
  engines:
    ready
      ? [
          { id: "omnivoice", name: "VoiceStudio (k2-fsa/OmniVoice, 600+ languages)", available: true, reason: null, cloning: true, design: true, presets: [], device: "cuda" },
          { id: "voxcpm2", name: "VoxCPM2 (30 langs, studio 48 kHz, voice design)", available: true, reason: null, cloning: true, design: true, presets: [], device: "cuda" },
          {
            id: "kittentts",
            name: "KittenTTS (English, 8 preset voices, CPU realtime)",
            available: true,
            reason: null,
            cloning: false,
            design: false,
            presets: ["expr-voice-2-f", "expr-voice-2-m", "expr-voice-3-f", "expr-voice-3-m"],
            device: "cpu",
          },
          { id: "cosyvoice", name: "CosyVoice 3 (9 langs, zero-shot, instruct, Apache-2.0)", available: false, reason: "Moteur non installé", cloning: true, design: false, presets: [], device: null },
        ]
      : [],
  voices: ready ? vsVoices : [],
});
const vsCatalog = () => vsCatalogOf(vsStatus());
const vsArchetypes: VsArchetype[] = [
  { id: "documentary-narrator", name: "Documentary Narrator", icon: "book-open", useCase: "narration", gender: "male", age: "middle-aged", whisper: false, language: "English", featured: true },
  { id: "bedtime-storyteller", name: "Bedtime Storyteller", icon: "moon", useCase: "narration", gender: "female", age: "elderly", whisper: false, language: "English", featured: true },
  { id: "energetic-creator", name: "Energetic Creator", icon: "zap", useCase: "social", gender: "female", age: "young adult", whisper: false, language: "English", featured: true },
  { id: "late-night-host", name: "Late Night Host", icon: "tv", useCase: "entertainment", gender: "male", age: "young adult", whisper: false, language: "English", featured: true },
  { id: "asmr-whisper", name: "ASMR Whisper", icon: "feather", useCase: "characters", gender: "female", age: "young adult", whisper: true, language: "English", featured: true },
  { id: "radio-ad", name: "Radio Ad Voice", icon: "megaphone", useCase: "advertisement", gender: "male", age: "middle-aged", whisper: false, language: "English", featured: true },
  { id: "science-teacher", name: "Science Teacher", icon: "graduation-cap", useCase: "informative", gender: "female", age: "middle-aged", whisper: false, language: "French", featured: true },
  { id: "friendly-podcaster", name: "Friendly Podcaster", icon: "mic", useCase: "conversational", gender: "male", age: "young adult", whisper: false, language: "English", featured: true },
  { id: "teen-gamer", name: "Teen Gamer", icon: "gamepad", useCase: "social", gender: "male", age: "teenager", whisper: false, language: "English", featured: false },
  { id: "wise-grandpa", name: "Wise Grandpa", icon: "book-open", useCase: "narration", gender: "male", age: "elderly", whisper: false, language: "English", featured: false },
];

// ───────────────────────────── Onglet VoiceStudio ─────────────────────────────

const nowS = () => Math.floor(Date.now() / 1000);

/** Son de démonstration (note douce, WAV) : le lecteur fonctionne aussi dans l'aperçu navigateur. */
function demoWav(seconds = 3): ArrayBuffer {
  const rate = 16000;
  const n = Math.floor(rate * seconds);
  const buf = new ArrayBuffer(44 + n * 2);
  const v = new DataView(buf);
  const tag = (o: number, t: string) => [...t].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  tag(0, "RIFF");
  v.setUint32(4, 36 + n * 2, true);
  tag(8, "WAVE");
  tag(12, "fmt ");
  v.setUint32(16, 16, true);
  v.setUint16(20, 1, true);
  v.setUint16(22, 1, true);
  v.setUint32(24, rate, true);
  v.setUint32(28, rate * 2, true);
  v.setUint16(32, 2, true);
  v.setUint16(34, 16, true);
  tag(36, "data");
  v.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) {
    const t = i / rate;
    const fade = Math.min(1, t * 8, (seconds - t) * 4);
    v.setInt16(44 + i * 2, Math.round(Math.sin(2 * Math.PI * 220 * t) * 2200 * fade * (0.6 + 0.4 * Math.sin(2 * Math.PI * 3 * t))), true);
  }
  return buf;
}

const vsTakes: VsTake[] = [
  {
    id: "t4",
    text: "Bonjour et bienvenue ! Aujourd'hui, je vous montre trois astuces toutes simples pour gagner du temps chaque matin.",
    mode: "clone",
    language: "fr",
    profileId: "a3f9c2e1b7d04f6e8a2c",
    instruct: null,
    audioPath: "t4.wav",
    duration: 7.8,
    seed: 42,
    starred: true,
    createdAt: nowS() - 640,
  },
  {
    id: "t3",
    text: "Il était une fois, dans un village au bord de la mer, une petite fille qui collectionnait les coquillages.",
    mode: "clone",
    language: "fr",
    profileId: "c81d4e7f2a9b40c3b5e6",
    instruct: null,
    audioPath: "t3.wav",
    duration: 6.9,
    seed: 42,
    starred: false,
    createdAt: nowS() - 3 * 3600,
  },
  { id: "t2", text: "rain on a window", mode: "sfx", language: null, profileId: null, instruct: null, audioPath: "t2.wav", duration: 10, seed: 7, starred: false, createdAt: nowS() - 86400 },
  {
    id: "t1",
    text: "Welcome back to the channel! Today we're testing the new camera, and the results are honestly surprising.",
    mode: "clone",
    language: "en",
    profileId: null,
    instruct: null,
    audioPath: "t1.wav",
    duration: 6.2,
    seed: 42,
    starred: false,
    createdAt: nowS() - 2 * 86400,
  },
];

/** Travaux de démonstration : l'avancement suit l'horloge. */
interface DemoJob {
  job: VsJob;
  ms: number;
  stages: string[];
  output: string;
}

const DEMO_FOLDER = "/home/demo/Vidéos/MyIAStudio/VoiceStudio";
const LANG_FR: Record<string, string> = { fr: "français", en: "anglais", es: "espagnol", de: "allemand", it: "italien", pt: "portugais", ar: "arabe", nl: "néerlandais" };

function demoJob(kind: VsJob["kind"], title: string, ms: number, stages: string[], output: string, agoS = 0): DemoJob {
  return {
    job: {
      id: `job-${kind}-${Date.now()}-${Math.round(Math.random() * 1e6)}`,
      kind,
      title,
      status: "running",
      stage: stages[0],
      progress: 0,
      detail: null,
      output: null,
      error: null,
      notes: [],
      startedAt: nowS() - agoS,
      finishedAt: null,
    },
    ms,
    stages,
    output,
  };
}

function jobView(d: DemoJob): VsJob {
  const j = d.job;
  if (j.status !== "running") return j;
  const p = ((Date.now() / 1000 - j.startedAt) * 1000) / d.ms;
  if (p >= 1) return Object.assign(j, { status: "done", progress: 1, stage: "Terminé", detail: null, output: d.output, finishedAt: nowS() });
  const left = Math.ceil((d.ms * (1 - p)) / 60000);
  return Object.assign(j, {
    progress: p,
    stage: d.stages[Math.min(d.stages.length - 1, Math.floor(p * d.stages.length))],
    detail: `environ ${left} min restante${left > 1 ? "s" : ""}`,
  });
}

const bookStages = (n: number, master: boolean) => [...Array.from({ length: n }, (_, i) => `Chapitre ${i + 1} sur ${n}`), "Assemblage du livre", master ? "Mise aux normes du son" : "Finitions"];

const vsJobs: DemoJob[] = [
  demoJob("book", "Le Petit Voyageur", 8 * 60_000, bookStages(8, true), `${DEMO_FOLDER}/Livres audio/Le Petit Voyageur.m4b`, 150),
  (() => {
    const d = demoJob("dub", "interview.mp4 → anglais", 1000, [], `${DEMO_FOLDER}/Doublages/interview (EN).mp4`, 1300);
    Object.assign(d.job, { status: "done", progress: 1, stage: "Terminé", output: d.output, finishedAt: nowS() - 1080 });
    d.job.notes = ["2 répliques sont dites avec la voix par défaut : la voix d'origine était trop courte pour être imitée."];
    return d;
  })(),
];

const DEMO_BOOK = `# Chapitre 1 — Le départ
Le matin où tout a commencé, la ville dormait encore. Léa referma doucement la porte derrière elle, son sac sur l'épaule.

# Chapitre 2 — La rencontre
Sur le quai de la gare, un vieil homme lui tendit une carte jaunie. « Tu en auras besoin », dit-il simplement.

# Chapitre 3 — La traversée
Le train longeait la mer. Par la fenêtre, Léa regardait les vagues effacer les traces du rivage.
`;

const DEMO_LINES: VsTranscriptLine[] = [
  { start: 0.4, end: 3.1, text: "Bonjour à tous et bienvenue dans ce nouvel épisode.", speaker: "SPEAKER_00" },
  { start: 3.4, end: 6.8, text: "Aujourd'hui, on reçoit une invitée passionnante.", speaker: "SPEAKER_00" },
  { start: 7.2, end: 9.9, text: "Merci de m'avoir invitée, je suis ravie d'être là.", speaker: "SPEAKER_01" },
  { start: 10.3, end: 14.6, text: "Alors, racontez-nous comment tout a commencé.", speaker: "SPEAKER_00" },
  { start: 15.0, end: 21.2, text: "Tout a commencé dans un petit garage, avec deux amis et beaucoup d'idées.", speaker: "SPEAKER_01" },
];

// « ?sfx=missing » dans l'adresse montre les effets sonores pas encore installés.
const sfxMissing = typeof location !== "undefined" && new URLSearchParams(location.search).get("sfx") === "missing";
// « ?keys=none » dans l'adresse montre l'application sans aucune clé API enregistrée.
const noKeys = typeof location !== "undefined" && new URLSearchParams(location.search).get("keys") === "none";

export async function mockInvoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  switch (cmd) {
    case "app_info":
      return delay({
        version: "0.3.0",
        os: "aperçu",
        dataDir: "~/.local/share/com.myiastudio.app",
        outputDir: "~/Vidéos/MyIAStudio",
        vaultStorage: "trousseau du système",
        ffmpeg: { path: "ffmpeg", version: "ffmpeg version 7.1", hasAss: true, source: "intégré à l'application" },
        ffmpegError: null,
      });
    case "get_settings":
      return delay(settings);
    case "save_settings":
      Object.assign(settings, args.settings);
      if (settings.freeOnly) makeFree(settings);
      return delay(settings);

    // Studio
    case "studio_recent": {
      const list: Conversation[] = [...projects]
        .sort((a, b) => b.updatedAt - a.updatedAt)
        .map((p) => ({
          id: p.id,
          title: p.title,
          status: p.status,
          running: p.status === "running",
          approved: p.videoApprovedAt != null,
          thumbnailPath: p.thumbnailPath,
          updatedAt: p.updatedAt,
        }));
      return delay(list);
    }
    case "studio_get":
      return delay(studio(String(args.id)));
    case "studio_send": {
      let id = args.projectId as string | null;
      if (!id) {
        id = `n${Date.now()}`;
        projects.unshift(project(id, "Nouvelle vidéo", "draft", 0));
        conversations[id] = [];
        stepState[id] = "plan";
      }
      const list = conversations[id] ?? (conversations[id] = []);
      const paths = (args.attachments as string[]) ?? [];
      list.push(
        msg(id, "user", String(args.text ?? ""), 0, {
          attachments: paths.map((p) => ({ path: p, kind: /\.(mp4|mov|webm)$/i.test(p) ? "video" : "image", name: p.split(/[\\/]/).pop() ?? p })),
        }),
      );
      list.push(msg(id, "assistant", "Voici une première proposition. Dis-moi ce que tu veux changer, ou génère la vidéo.", 0, { plan: pyramides }));
      const p = projects.find((x) => x.id === id)!;
      p.title = pyramides.title;
      p.metadata = { title: pyramides.title, description: pyramides.description, hashtags: pyramides.hashtags };
      return delay(studio(id), 1400);
    }
    case "studio_generate":
    case "studio_redo": {
      const p = projects.find((x) => x.id === args.id);
      if (p) {
        p.status = "running";
        stepState[p.id] = "running";
      }
      return delay(null);
    }
    case "studio_new_metadata":
      return delay(studio(String(args.id)), 900);
    case "studio_translate": {
      const src = projects.find((x) => x.id === args.id) ?? projects[0];
      const language = String(args.language);
      const id = `t${Date.now()}`;
      const title = `${src.title} (${language})`;
      projects.unshift(
        project(id, title, "running", 0, {
          config: { ...src.config, language },
          metadata: src.metadata ? { ...src.metadata, title } : null,
          thumbnailPath: src.thumbnailPath,
        }),
      );
      const plan = [...(conversations[src.id] ?? [])].reverse().find((m) => m.plan)?.plan ?? pyramides;
      conversations[id] = [
        msg(id, "user", `Version en ${language} de « ${src.title} »`, 0),
        msg(id, "assistant", `Voici la version en ${language} : mêmes images, texte traduit. La voix et les sous-titres sont refaits dans cette langue.`, 0, {
          plan: { ...plan, title, language },
        }),
      ];
      stepState[id] = "running";
      return delay(id, 1500);
    }
    case "set_video_approved": {
      const p = projects.find((x) => x.id === args.id);
      if (p) p.videoApprovedAt = args.approved ? now : null;
      return delay(null);
    }
    case "approved_videos": {
      const list: ApprovedVideo[] = projects
        .filter((p) => p.videoApprovedAt != null)
        .sort((a, b) => (b.videoApprovedAt ?? 0) - (a.videoApprovedAt ?? 0))
        .map((p) => ({ ...p, posts: posts.filter((x) => x.projectId === p.id) }));
      return delay(list);
    }
    case "delete_project": {
      const i = projects.findIndex((x) => x.id === args.id);
      if (i >= 0) projects.splice(i, 1);
      return delay(null);
    }
    case "cancel_project":
      return delay(true);

    // Clés et modèles
    case "list_prompts":
      return delay(prompts);
    case "list_secrets":
      if (noKeys) return delay([{ name: "anthropic", label: "Anthropic (Claude)", set: false, masked: null }]);
      return delay([
        { name: "anthropic", label: "Anthropic (Claude)", set: true, masked: "sk-a…9f3c" },
        { name: "openai", label: "OpenAI", set: false, masked: null },
        { name: "gemini", label: "Google Gemini", set: true, masked: "AIza…x81Q" },
        { name: "fal", label: "fal.ai", set: false, masked: null },
        { name: "pexels", label: "Pexels", set: false, masked: null },
        { name: "voicestudio", label: "VoiceStudio — clé d'accès (seulement sur un autre ordinateur)", set: false, masked: null },
        { name: "oauth:google_client_secret", label: "Google OAuth — client secret", set: true, masked: "GOCS…k2Pq" },
        { name: "oauth:tiktok_client_secret", label: "TikTok — client secret", set: true, masked: "tk_s…Q7wd" },
        { name: "oauth:meta_app_secret", label: "Meta — clé secrète de l'app", set: false, masked: null },
      ]);
    case "configured_providers":
      return delay(["anthropic", "gemini", "elevenlabs"]);
    case "list_models": {
      const m: Record<string, { id: string; name: string }[]> = {
        anthropic: [
          { id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5" },
          { id: "claude-opus-5-5", name: "Claude Opus 5.5" },
          { id: "claude-haiku-5-5", name: "Claude Haiku 5.5" },
        ],
        gemini: [
          { id: "gemini-flash-latest", name: "Gemini Flash (dernière version)" },
          { id: "gemini-pro-latest", name: "Gemini Pro (dernière version)" },
        ],
        gemini_image: [
          { id: "gemini-2.5-flash-image", name: "Nano Banana (Gemini 2.5 Flash Image)" },
          { id: "imagen-4.0-generate-001", name: "Imagen 4" },
        ],
        elevenlabs: [
          { id: "eleven_multilingual_v2", name: "Eleven Multilingual v2" },
          { id: "eleven_v3", name: "Eleven v3" },
          { id: "eleven_flash_v2_5", name: "Eleven Flash v2.5" },
        ],
      };
      return delay(m[String(args.provider)] ?? []);
    }
    case "list_eleven_accounts":
    case "refresh_eleven_accounts":
      return delay(eleven);
    case "list_voices":
      return delay([
        { voiceId: "JBFqnCBsd6RMkjVDRZzb", name: "George", category: "premade", description: "Chaleureux, narrateur", previewUrl: null, labels: {} },
        { voiceId: "EXAVITQu4vr4xnSDxMaL", name: "Sarah", category: "premade", description: "Douce, jeune", previewUrl: null, labels: {} },
      ]);
    case "test_provider":
      return delay("Clé valide ✔ — 12 modèles disponibles");

    // VoiceStudio
    case "voicestudio_status":
      return delay(vsStatus());
    case "voicestudio_catalog":
      return delay(vsCatalog(), 300);
    case "voicestudio_install": {
      if (vsInstallRunning()) throw "VoiceStudio est déjà en cours d'installation.";
      vsSim.install = { stage: "download", version: "", received: 0, total: 0, message: null };
      vsSim.installStart = Date.now();
      return delay(vsSim.install);
    }
    case "voicestudio_install_state":
      return delay(vsInstallNow(), 60);
    case "voicestudio_install_cancel":
      if (vsInstallRunning()) vsSim.install = { ...vsSim.install!, stage: "cancelled", message: "Installation annulée." };
      return delay(null);
    case "voicestudio_open":
    case "voicestudio_start":
      vsLaunch();
      return delay(null, 300);
    case "voicestudio_clone":
    case "voicestudio_design": {
      const v: VsVoice = {
        id: `v${Date.now()}`,
        name: String(args.name),
        kind: cmd === "voicestudio_clone" ? "clone" : "design",
        language: cmd === "voicestudio_clone" ? "French" : "Auto",
        description: "",
      };
      vsVoices.push(v);
      return delay(v, 1500);
    }
    case "voicestudio_archetypes": {
      const q = (args.query ?? {}) as { q?: string; gender?: string; age?: string; featured?: boolean; offset?: number };
      const text = (q.q ?? "").trim().toLowerCase();
      const list = vsArchetypes.filter(
        (a) =>
          (!q.featured || a.featured) &&
          (!q.gender || a.gender === q.gender) &&
          (!q.age || a.age === q.age) &&
          (!text || a.name.toLowerCase().includes(text) || a.useCase.includes(text)),
      );
      const offset = q.offset ?? 0;
      return delay({ total: list.length, items: list.slice(offset, offset + 48) }, 250);
    }
    case "voicestudio_use_archetype": {
      const a = vsArchetypes.find((x) => x.id === args.id);
      const v: VsVoice = { id: `v${Date.now()}`, name: String(args.name ?? a?.name ?? "Voix"), kind: "design", language: a?.language ?? "Auto", description: "" };
      vsVoices.push(v);
      return delay(v, 600);
    }
    case "voicestudio_rename": {
      const v = vsVoices.find((x) => x.id === args.id);
      if (v) v.name = String(args.name);
      return delay(null);
    }
    case "voicestudio_delete": {
      const i = vsVoices.findIndex((x) => x.id === args.id);
      if (i >= 0) vsVoices.splice(i, 1);
      return delay(null);
    }
    case "voicestudio_try":
    case "voicestudio_archetype_preview":
    case "voicestudio_voice_audio":
    case "voicestudio_media":
      // Note de démonstration : le vrai son vient de VoiceStudio, dans l'application.
      return delay(demoWav(cmd === "voicestudio_media" ? 6 : 3), 400);

    // Onglet VoiceStudio
    case "voicestudio_speak": {
      const r = args.request as VsSpeakRequest;
      const id = `t${Date.now()}`;
      const take: VsTake = {
        id,
        text: r.text.trim(),
        mode: r.instruct ? "design" : "clone",
        language: r.language || null,
        profileId: r.voiceKind === "profile" ? r.voiceId : null,
        instruct: r.instruct || null,
        audioPath: `${id}.wav`,
        duration: Math.max(1.5, Math.round((r.text.length / 14) * 10) / 10),
        seed: r.seed ?? 42,
        starred: false,
        createdAt: nowS(),
      };
      vsTakes.unshift(take);
      return delay(take, 1100);
    }
    case "voicestudio_history":
      return delay(vsTakes, 250);
    case "voicestudio_history_delete": {
      const i = vsTakes.findIndex((t) => t.id === args.id);
      if (i >= 0) vsTakes.splice(i, 1);
      return delay(null);
    }
    case "voicestudio_history_star": {
      const t = vsTakes.find((x) => x.id === args.id);
      if (t) t.starred = Boolean(args.starred);
      return delay(null);
    }
    case "voicestudio_history_clear":
      vsTakes.splice(0);
      return delay(null);
    case "voicestudio_transcribe_file": {
      const o = (args.options ?? {}) as { language?: string; speakers?: boolean };
      const lines = DEMO_LINES.map((l) => ({ ...l, speaker: o.speakers ? l.speaker : null }));
      return delay({ text: lines.map((l) => l.text).join(" "), lines, language: o.language || "fr", duration: 21.6, engine: "whisper", warning: null }, 1500);
    }
    case "voicestudio_convert": {
      const id = `c${Date.now()}`;
      const video = /\.(mp4|mov|m4v|mkv)$/i.test(String(args.path ?? ""));
      return delay({ id, audioPath: `${id}.wav`, videoPath: video ? `${id}.mp4` : null, text: DEMO_LINES[0].text, duration: 12.4, note: null }, 1500);
    }
    case "voicestudio_sfx_status": {
      const st: VsSfxStatus = sfxMissing
        ? { available: false, installed: false, supported: true, reason: "not installed", reasonCode: "not_installed", minSeconds: 1, maxSeconds: 30, defaultSeconds: 10, downloadBytes: 4_600_000_000 }
        : { available: true, installed: true, supported: true, reason: null, reasonCode: null, minSeconds: 1, maxSeconds: 30, defaultSeconds: 10, downloadBytes: 4_600_000_000 };
      return delay(st, 200);
    }
    case "voicestudio_sfx": {
      const id = `s${Date.now()}`;
      return delay({ id, audioPath: `${id}.wav`, videoPath: null, text: String(args.prompt ?? ""), duration: Number(args.duration ?? 10), note: null }, 1400);
    }
    case "voicestudio_clean":
      return delay({ id: null, audioPath: `clean-${Date.now()}.wav`, videoPath: null, text: null, duration: 18.2, note: null }, 1300);
    case "voicestudio_book_import":
      return delay({ text: DEMO_BOOK, chapters: 3 }, 700);
    case "voicestudio_book_plan": {
      const chapters: { title: string; chars: number }[] = [];
      for (const line of String(args.text ?? "").split("\n")) {
        const h = line.match(/^#{1,3}\s+(.*)$/);
        if (h) chapters.push({ title: h[1].trim(), chars: 0 });
        else if (line.trim()) {
          if (!chapters.length) chapters.push({ title: "", chars: 0 });
          chapters[chapters.length - 1].chars += line.length + 1;
        }
      }
      const kept = chapters.filter((c) => c.chars > 0);
      return delay({ chapters: kept, chars: kept.reduce((n, c) => n + c.chars, 0) }, 200);
    }
    case "voicestudio_book_start": {
      const r = args.request as VsBookRequest;
      if (!r.text.trim()) return Promise.reject("Ajoute le texte du livre (ou importe un fichier).");
      const title = r.title.trim() || "Livre audio";
      const n = Math.max(1, (r.text.match(/^#{1,3}\s+/gm) ?? []).length);
      const d = demoJob("book", title, 40_000, bookStages(n, r.master), `${DEMO_FOLDER}/Livres audio/${title}.${r.format}`);
      vsJobs.unshift(d);
      return delay(jobView(d), 400);
    }
    case "voicestudio_dub_start": {
      const r = args.request as VsDubRequest;
      const file = r.path.split(/[\\/]/).pop() || "vidéo.mp4";
      const stages = [
        "Envoi de la vidéo à VoiceStudio",
        "Séparation de la voix et du fond",
        "Transcription",
        r.translator === "voicestudio" ? "Traduction par VoiceStudio" : "Traduction par l'IA",
        "Lecture des répliques",
        "Assemblage",
      ];
      const d = demoJob("dub", `${file} → ${LANG_FR[r.target] ?? r.target}`, 50_000, stages, `${DEMO_FOLDER}/Doublages/${file.replace(/\.[^.]+$/, "")} (${r.target.toUpperCase()}).mp4`);
      vsJobs.unshift(d);
      return delay(jobView(d), 400);
    }
    case "voicestudio_jobs":
      return delay(vsJobs.map(jobView), 150);
    case "voicestudio_job_cancel": {
      const d = vsJobs.find((x) => x.job.id === args.id);
      if (d && d.job.status === "running") Object.assign(d.job, { status: "cancelled", stage: "Arrêté", finishedAt: nowS() });
      return delay(Boolean(d));
    }
    case "voicestudio_job_dismiss": {
      const i = vsJobs.findIndex((x) => x.job.id === args.id && x.job.status !== "running");
      if (i >= 0) vsJobs.splice(i, 1);
      return delay(null);
    }
    case "voicestudio_folder":
      return delay(DEMO_FOLDER);
    case "voicestudio_export":
    case "voicestudio_save_text":
      return delay(null, 300);

    // Réseaux sociaux
    case "list_social_accounts":
      return delay(accounts);
    case "list_posts":
      return delay(posts);
    case "connect_social":
    case "connect_instagram_token":
      return delay(accounts.filter((a) => a.platform === (args.platform ?? "instagram")), 900);
    case "check_social_account":
      return delay(accounts.find((a) => a.id === args.id) ?? accounts[0]);
    case "disconnect_social": {
      const i = accounts.findIndex((a) => a.id === args.id);
      if (i >= 0) accounts.splice(i, 1);
      return delay(null);
    }
    case "schedule_posts":
    case "update_post":
    case "publish_post_now":
    case "cancel_post":
    case "delete_post":
    case "set_secret":
    case "save_prompt":
    case "reset_prompt":
      return delay(null);
    case "add_eleven_account":
      return delay(eleven[0]);
    default:
      return delay(null);
  }
}
