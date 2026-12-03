// Données de démonstration utilisées quand l'interface tourne dans un simple navigateur
// (aperçu / développement de l'UI). Dans l'application, tout passe par Rust.

import type {
  AppSettings,
  Dashboard,
  ElevenAccount,
  Post,
  Project,
  ProjectSummary,
  PromptTemplate,
  Scene,
  SocialAccount,
  Step,
  Style,
} from "./types";

const now = Math.floor(Date.now() / 1000);
const H = 3600;

const settings: AppSettings = {
  outputDir: "",
  ffmpegPath: "",
  language: "français",
  format: "9:16",
  durationSec: 45,
  fps: 30,
  analysis: { provider: "gemini", model: "gemini-flash-latest" },
  script: { provider: "anthropic", model: "claude-sonnet-5-5" },
  metadata: { provider: "anthropic", model: "claude-haiku-5-5" },
  transcription: "openai",
  visuals: {
    provider: "gemini_image",
    model: "gemini-2.5-flash-image",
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
    voiceId: "JBFqnCBsd6RMkjVDRZzb",
    voiceName: "George",
    modelId: "eleven_multilingual_v2",
    stability: 0.45,
    similarityBoost: 0.8,
    style: 0.15,
    speed: 1.05,
    speakerBoost: true,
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
  reviewScript: true,
  publishing: {
    defaultHashtags: "#shorts #ia",
    youtubeCategoryId: "22",
    youtubePrivacy: "public",
    youtubeShortsTag: true,
    aiDisclosure: true,
    madeForKids: false,
    tiktokMode: "direct",
    instagramShareToFeed: true,
    graphApiVersion: "v24.0",
  },
  oauth: { googleClientId: "", tiktokClientKey: "", metaAppId: "", metaConfigId: "" },
  minimizeToTray: true,
};

function steps(state: "done" | "running" | "review" | "error"): Step[] {
  const names: Step["step"][] = ["script", "voice", "visuals", "subtitles", "render"];
  return names.map((step, i) => {
    let status: Step["status"] = "done";
    let progress = 1;
    if (state === "running") {
      status = i < 2 ? "done" : i === 2 ? "running" : "pending";
      progress = i === 2 ? 0.6 : i < 2 ? 1 : 0;
    } else if (state === "review") {
      status = i === 0 ? "done" : "pending";
      progress = i === 0 ? 1 : 0;
    } else if (state === "error") {
      status = i < 2 ? "done" : i === 2 ? "error" : "pending";
      progress = i < 2 ? 1 : 0;
    }
    return { step, status, progress, message: status === "running" ? "5/8 scènes" : null, updatedAt: now };
  });
}

function project(id: string, title: string, status: Project["status"], ago: number, extra: Partial<Project> = {}): Project {
  return {
    id,
    styleId: "s1",
    title,
    topic: title,
    status,
    approved: status !== "review",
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
      reviewScript: true,
      instructions: "",
      variation: 1,
      variationCount: 1,
    },
    metadata:
      status === "done"
        ? {
            title,
            description: "Une histoire vraie et méconnue racontée en moins d'une minute.",
            hashtags: ["#histoire", "#culture", "#shorts", "#ia"],
          }
        : null,
    dir: `/Vidéos/MyIAStudio/${id}`,
    outputPath: status === "done" ? `/Vidéos/MyIAStudio/${id}/final.mp4` : null,
    thumbnailPath: null,
    duration: status === "done" ? 47.3 : null,
    error: status === "error" ? "1 visuel(s) en échec (scènes 6). Corrige le prompt ou change de fournisseur, puis relance." : null,
    createdAt: now - ago,
    updatedAt: now - ago + 600,
    ...extra,
  };
}

const projects: Project[] = [
  project("p1", "Le mystère des pyramides de Gizeh", "running", 0.5 * H),
  project("p2", "Pourquoi le ciel est bleu ?", "review", 2 * H),
  project("p3", "L'incroyable histoire du Titanic", "done", 26 * H),
  project("p4", "5 faits fous sur les pieuvres", "done", 50 * H),
  project("p5", "La chute de l'Empire romain", "error", 72 * H),
];

const stateOf: Record<string, "done" | "running" | "review" | "error"> = {
  p1: "running",
  p2: "review",
  p3: "done",
  p4: "done",
  p5: "error",
};

const scenes: Scene[] = [
  "Il y a 4500 ans, des milliers d'ouvriers ont déplacé des blocs de 2 tonnes... sans roue.",
  "Pendant des siècles, on a cru à des esclaves. Les archéologues ont découvert l'inverse.",
  "Près des pyramides, un village entier : boulangeries, brasseries, et même des médecins.",
  "Les ouvriers étaient payés en pain et en bière — environ 4 litres par jour.",
  "Leur secret ? Mouiller le sable devant les traîneaux pour diviser l'effort par deux.",
  "Abonne-toi pour la suite : la vraie raison de l'orientation parfaite des pyramides.",
].map((narration, idx) => ({
  idx,
  narration,
  visualPrompt: "Ancient Egyptian workers pulling a massive limestone block on a wooden sledge, golden hour, cinematic",
  searchQuery: "egypt pyramids workers",
  onScreenText: idx === 0 ? "SANS ROUE ?!" : "",
  audioPath: idx < 4 ? `/scenes/scene_00${idx}.wav` : null,
  audioDuration: idx < 4 ? 6.2 + idx * 0.4 : null,
  visualPath: idx < 3 ? `/scenes/scene_00${idx}.png` : null,
  visualKind: idx < 3 ? "image" : null,
  voiceAccount: idx < 4 ? "Compte principal" : null,
  status: idx < 3 ? "done" : idx === 3 ? "running" : "pending",
  error: null,
}));

const accounts: SocialAccount[] = [
  { id: "a1", platform: "youtube", displayName: "Histoires Express", externalId: "UC1", meta: {}, tokenExpiresAt: now + H, status: "ok", createdAt: now - 900 * H },
  { id: "a2", platform: "tiktok", displayName: "histoires.express", externalId: "tt1", meta: { username: "histoires.express" }, tokenExpiresAt: now + 20 * H, status: "ok", createdAt: now - 800 * H },
  { id: "a3", platform: "instagram", displayName: "@histoires.express", externalId: "ig1", meta: { mode: "facebook" }, tokenExpiresAt: null, status: "ok", createdAt: now - 700 * H },
];

function post(id: string, acc: SocialAccount, status: Post["status"], at: number, projectId = "p3"): Post {
  const p = projects.find((x) => x.id === projectId)!;
  return {
    id,
    projectId,
    projectTitle: p.title,
    thumbnailPath: null,
    accountId: acc.id,
    accountName: acc.displayName,
    platform: acc.platform,
    title: p.title,
    caption: "Une histoire vraie et méconnue racontée en moins d'une minute.",
    hashtags: ["#histoire", "#culture", "#shorts"],
    options: {},
    scheduledAt: at,
    status,
    externalId: status === "published" ? "abc" : null,
    externalUrl: status === "published" ? "https://www.youtube.com/shorts/abc" : null,
    error: status === "failed" ? "TikTok : spam_risk_too_many_posts — limite quotidienne de publications atteinte" : null,
    attempts: status === "failed" ? 1 : 0,
    createdAt: now - 30 * H,
    updatedAt: now - 2 * H,
  };
}

const posts: Post[] = [
  post("x1", accounts[0], "scheduled", now + 3 * H, "p4"),
  post("x2", accounts[1], "scheduled", now + 3 * H, "p4"),
  post("x3", accounts[2], "scheduled", now + 3 * H, "p4"),
  post("x4", accounts[0], "published", now - 20 * H),
  post("x5", accounts[1], "failed", now - 20 * H),
  post("x6", accounts[2], "published", now - 20 * H),
];

const eleven: ElevenAccount[] = [
  { id: "e1", label: "Compte principal", email: "principal@exemple.fr", priority: 0, enabled: true, status: "ok", tier: "free", characterCount: 3120, characterLimit: 10000, resetAt: now + 12 * 24 * H, lastError: null, lastCheckedAt: now - H, createdAt: now },
  { id: "e2", label: "Compte 2", email: "second@exemple.fr", priority: 1, enabled: true, status: "exhausted", tier: "free", characterCount: 10000, characterLimit: 10000, resetAt: now + 3 * 24 * H, lastError: "Quota de caractères épuisé", lastCheckedAt: now - H, createdAt: now },
  { id: "e3", label: "Compte 3", email: "troisieme@exemple.fr", priority: 2, enabled: true, status: "ok", tier: "free", characterCount: 0, characterLimit: 10000, resetAt: now + 25 * 24 * H, lastError: null, lastCheckedAt: now - H, createdAt: now },
];

const styles: Style[] = [
  {
    id: "s1",
    name: "Histoire captivante",
    description: "Faits historiques surprenants, ton mystérieux, rythme rapide",
    instructions: "Toujours commencer par une question choc. Terminer par un appel à s'abonner.",
    analysis:
      "## Structure\n- Hook de 2 secondes avec une question\n- 5 à 7 scènes courtes\n## Ton\nMystérieux, phrases courtes, vocabulaire simple.",
    references: [
      { id: "r1", kind: "youtube", value: "https://www.youtube.com/shorts/exemple", note: "Le rythme du montage" },
      { id: "r2", kind: "video", value: "/Vidéos/references/exemple.mp4", note: "" },
    ],
    overrides: {},
    createdAt: now - 1000 * H,
    updatedAt: now - 10 * H,
  },
];

const prompts: PromptTemplate[] = ["script", "analysis", "metadata"].map((kind) => ({
  kind,
  content: `(Prompt « ${kind} » — aperçu navigateur)`,
  isDefault: true,
  defaultContent: "",
  variables: kind === "script" ? ["language", "duration", "word_budget", "format", "style", "instructions", "topic"] : ["language"],
}));

function summary(p: Project): ProjectSummary {
  return { ...p, styleName: "Histoire captivante", running: p.status === "running", steps: steps(stateOf[p.id] ?? "done") };
}

const delay = <T,>(v: T) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), 120));

export async function mockInvoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  switch (cmd) {
    case "app_info":
      return delay({
        version: "0.1.0",
        os: "aperçu",
        dataDir: "~/.local/share/com.myiastudio.app",
        outputDir: "~/Vidéos/MyIAStudio",
        vaultStorage: "trousseau du système",
        ffmpeg: { path: "ffmpeg", version: "ffmpeg version 7.1", hasAss: true, source: "installé sur le système" },
        ffmpegError: null,
      });
    case "get_settings":
      return delay(settings);
    case "save_settings":
      return delay(args.settings);
    case "dashboard": {
      const d: Dashboard = {
        projectsTotal: projects.length,
        projectsRunning: 1,
        projectsDone: 2,
        projectsReview: 1,
        projectsError: 1,
        postsScheduled: 3,
        postsPublished: 2,
        postsFailed: 1,
        upcomingPosts: posts.filter((p) => p.status === "scheduled"),
        recentPosts: posts.filter((p) => p.status !== "scheduled"),
        recentProjects: projects,
        elevenRemaining: 16880,
        elevenUsable: 2,
        elevenTotal: 3,
        socialAccounts: 3,
        providers: ["anthropic", "gemini", "elevenlabs", "pexels"],
        ffmpegOk: true,
      };
      return delay(d);
    }
    case "list_projects":
      return delay(projects.map(summary));
    case "get_project_detail": {
      const p = projects.find((x) => x.id === args.id) ?? projects[0];
      return delay({
        project: p,
        styleName: "Histoire captivante",
        running: p.status === "running",
        steps: steps(stateOf[p.id] ?? "done"),
        scenes,
        logs: [
          { id: 1, ts: now - 300, level: "info", message: "Script : Claude (Anthropic) / claude-sonnet-5-5" },
          { id: 2, ts: now - 280, level: "info", message: "Script prêt : « Le mystère des pyramides » — 6 scènes · 112 mots (~45 s)" },
          { id: 3, ts: now - 200, level: "info", message: "Voix : compte « Compte principal » (6 880 caractères restants)" },
          { id: 4, ts: now - 60, level: "warn", message: "Compte « Compte 2 » épuisé → bascule sur « Compte 3 »" },
        ],
        posts: posts.filter((x) => x.projectId === p.id),
      });
    }
    case "publishable_projects":
      return delay(projects.filter((p) => p.status === "done"));
    case "list_styles":
      return delay(styles);
    case "save_style":
      return delay(args.style);
    case "list_prompts":
      return delay(prompts);
    case "list_secrets":
      return delay([
        { name: "anthropic", label: "Anthropic (Claude)", set: true, masked: "sk-a…9f3c" },
        { name: "openai", label: "OpenAI (GPT, images, Whisper)", set: false, masked: null },
        { name: "gemini", label: "Google Gemini (texte, images, Veo)", set: true, masked: "AIza…x81Q" },
        { name: "fal", label: "fal.ai (Kling, Hailuo, Seedance...)", set: false, masked: null },
        { name: "pexels", label: "Pexels (vidéos libres de droits)", set: true, masked: "563b…a0d1" },
        { name: "oauth:google_client_secret", label: "Google OAuth — client secret", set: false, masked: null },
        { name: "oauth:tiktok_client_secret", label: "TikTok — client secret", set: false, masked: null },
        { name: "oauth:meta_app_secret", label: "Meta — clé secrète de l'app", set: false, masked: null },
      ]);
    case "configured_providers":
      return delay(["anthropic", "gemini", "pexels", "elevenlabs"]);
    case "list_models":
      return delay(
        args.provider === "anthropic"
          ? [
              { id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5" },
              { id: "claude-haiku-5-5", name: "Claude Haiku 5.5" },
              { id: "claude-opus-5-5", name: "Claude Opus 5.5" },
            ]
          : args.provider === "gemini"
            ? [
                { id: "gemini-flash-latest", name: "Gemini Flash (dernière version)" },
                { id: "gemini-pro-latest", name: "Gemini Pro (dernière version)" },
              ]
            : [],
      );
    case "list_eleven_accounts":
    case "refresh_eleven_accounts":
      return delay(eleven);
    case "list_voices":
      return delay([
        { voiceId: "JBFqnCBsd6RMkjVDRZzb", name: "George", category: "premade", description: "Chaleureux, narrateur", previewUrl: null, labels: { accent: "british", gender: "male" } },
        { voiceId: "EXAVITQu4vr4xnSDxMaL", name: "Sarah", category: "premade", description: "Douce, jeune", previewUrl: null, labels: { gender: "female" } },
      ]);
    case "list_voice_models":
      return delay([
        { id: "eleven_multilingual_v2", name: "Eleven Multilingual v2" },
        { id: "eleven_flash_v2_5", name: "Eleven Flash v2.5" },
        { id: "eleven_v3", name: "Eleven v3" },
      ]);
    case "list_social_accounts":
      return delay(accounts);
    case "list_posts":
      return delay(posts);
    case "test_provider":
      return delay("Clé valide ✔ — 12 modèles disponibles");
    case "classify_files":
      return delay([]);
    default:
      return delay(null);
  }
}
