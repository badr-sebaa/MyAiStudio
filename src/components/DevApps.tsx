// Formulaire « Applications développeur » : identifiants OAuth de l'utilisateur pour Google,
// TikTok et Meta. MyIAStudio n'étant pas hébergé, chacun crée ses propres applications.

import { Check, Copy, ExternalLink, Save } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { api, errorText } from "../lib/api";
import type { AppSettings, OAuthApps, SecretInfo } from "../lib/types";
import { PlatformIcon } from "./common";
import { Badge, Button, Card, CardHeader, Field, Input, Notice, toast } from "./ui";

export const TIKTOK_REDIRECT = "http://127.0.0.1:3455/callback/";
export const META_REDIRECT = "https://www.facebook.com/connect/login_success.html";

function CopyLine({ value }: { value: string }) {
  const [done, setDone] = useState(false);
  return (
    <div className="flex items-center gap-2 rounded-xl border border-line bg-bg px-3 py-2">
      <code className="flex-1 truncate font-mono text-xs text-ink selectable">{value}</code>
      <button
        type="button"
        className="text-ink-3 transition hover:text-ink"
        title="Copier"
        onClick={() => {
          void navigator.clipboard?.writeText(value).then(() => {
            setDone(true);
            setTimeout(() => setDone(false), 1500);
          });
        }}
      >
        {done ? <Check className="size-4 text-emerald-300" /> : <Copy className="size-4" />}
      </button>
    </div>
  );
}

function Steps({ children }: { children: ReactNode }) {
  return <ol className="ml-4 list-decimal space-y-1 text-[13px] leading-relaxed text-ink-2 marker:text-ink-3">{children}</ol>;
}

function Ext({ href, children }: { href: string; children: ReactNode }) {
  return (
    <button type="button" onClick={() => api.openUrl(href)} className="inline-flex items-center gap-1 text-accent hover:underline">
      {children} <ExternalLink className="size-3" />
    </button>
  );
}

function SecretField({ label, info, value, onChange, hint }: { label: string; info?: SecretInfo; value: string; onChange: (v: string) => void; hint?: ReactNode }) {
  return (
    <Field
      label={
        <span className="flex items-center gap-2">
          {label} {info?.set ? <Badge tone="success">{info.masked}</Badge> : <Badge>vide</Badge>}
        </span>
      }
      hint={hint}
    >
      <Input type="password" value={value} onChange={(e) => onChange(e.target.value)} placeholder={info?.set ? "Remplacer..." : "Colle le secret ici"} autoComplete="off" spellCheck={false} />
    </Field>
  );
}

export default function DevApps({ settings, onSaved }: { settings: AppSettings; onSaved: (s: AppSettings) => void }) {
  const [apps, setApps] = useState<OAuthApps>(settings.oauth);
  const [secrets, setSecrets] = useState<SecretInfo[]>([]);
  const [values, setValues] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);

  const loadSecrets = () => api.listSecrets().then(setSecrets).catch(() => {});
  useEffect(() => {
    void loadSecrets();
  }, []);
  useEffect(() => setApps(settings.oauth), [settings.oauth]);

  const info = (name: string) => secrets.find((s) => s.name === name);
  const set = (name: string) => (v: string) => setValues({ ...values, [name]: v });

  const save = async () => {
    setBusy(true);
    try {
      for (const [name, v] of Object.entries(values)) {
        if (v.trim()) await api.setSecret(name, v.trim());
      }
      const trimmed: OAuthApps = {
        googleClientId: apps.googleClientId.trim(),
        tiktokClientKey: apps.tiktokClientKey.trim(),
        metaAppId: apps.metaAppId.trim(),
        metaConfigId: apps.metaConfigId.trim(),
      };
      const saved = await api.saveSettings({ ...settings, oauth: trimmed });
      setValues({});
      await loadSecrets();
      onSaved(saved);
      toast("Applications enregistrées : tu peux connecter tes comptes.", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid gap-6">
      <Notice title="Pourquoi cette étape ?">
        MyIAStudio tourne uniquement sur ton ordinateur : il n'y a pas de serveur commun. Pour publier, YouTube, TikTok et Instagram demandent une
        « application développeur » à ton nom. C'est gratuit, à faire une seule fois (compte environ 15 minutes par plateforme). Tu peux créer les
        applications et les partager avec tes amis en les ajoutant comme testeurs. Les secrets sont stockés chiffrés sur ton ordinateur.
      </Notice>

      <Card>
        <CardHeader icon={<PlatformIcon platform="youtube" className="size-5" />} title="YouTube — projet Google Cloud" subtitle="API YouTube Data v3 avec un client OAuth de type « Application de bureau »." />
        <div className="grid gap-5 p-5 lg:grid-cols-2">
          <Steps>
            <li>
              Ouvre la <Ext href="https://console.cloud.google.com/projectcreate">console Google Cloud</Ext> et crée un projet.
            </li>
            <li>
              Active l'<Ext href="https://console.cloud.google.com/apis/library/youtube.googleapis.com">API YouTube Data v3</Ext>.
            </li>
            <li>
              Écran de consentement OAuth (« Google Auth Platform ») : type <b>Externe</b>, puis ajoute ton adresse Gmail (et celles de tes amis) dans les
              utilisateurs test.
            </li>
            <li>
              <Ext href="https://console.cloud.google.com/apis/credentials">Identifiants</Ext> → Créer un ID client OAuth → type <b>Application de bureau</b>.
              Aucune URL de redirection à saisir.
            </li>
            <li>Copie l'ID client et le code secret ci-contre.</li>
          </Steps>
          <div className="grid content-start gap-3">
            <Field label="ID client">
              <Input value={apps.googleClientId} onChange={(e) => setApps({ ...apps, googleClientId: e.target.value })} placeholder="1234-abc.apps.googleusercontent.com" spellCheck={false} />
            </Field>
            <SecretField label="Code secret du client" info={info("oauth:google_client_secret")} value={values["oauth:google_client_secret"] ?? ""} onChange={set("oauth:google_client_secret")} />
            <Notice tone="warning">
              Tant que l'application est « en test », la connexion expire au bout de 7 jours (il suffit de reconnecter le compte) et YouTube force les
              vidéos envoyées par un projet non audité en <b>privé</b>. Pour publier en public automatiquement, demande l'audit gratuit « YouTube API
              Services » à Google, ou repasse la vidéo en public dans YouTube Studio.
            </Notice>
          </div>
        </div>
      </Card>

      <Card>
        <CardHeader icon={<PlatformIcon platform="tiktok" className="size-5" />} title="TikTok — application développeur" subtitle="Login Kit + Content Posting API." />
        <div className="grid gap-5 p-5 lg:grid-cols-2">
          <Steps>
            <li>
              Sur <Ext href="https://developers.tiktok.com/apps">developers.tiktok.com</Ext>, crée une application (plateforme <b>Desktop</b>).
            </li>
            <li>
              Ajoute les produits <b>Login Kit</b> et <b>Content Posting API</b> (active « Direct Post »), avec les autorisations user.info.basic,
              video.upload et video.publish.
            </li>
            <li>Dans Login Kit, enregistre exactement cette adresse de redirection :</li>
            <CopyLine value={TIKTOK_REDIRECT} />
            <li>Ajoute ton compte TikTok (et ceux de tes amis) comme utilisateurs cibles du mode Sandbox, ou soumets l'app à la validation.</li>
            <li>Copie la Client key et le Client secret ci-contre.</li>
          </Steps>
          <div className="grid content-start gap-3">
            <Field label="Client key">
              <Input value={apps.tiktokClientKey} onChange={(e) => setApps({ ...apps, tiktokClientKey: e.target.value })} placeholder="aw1b2c3d4e5f" spellCheck={false} />
            </Field>
            <SecretField label="Client secret" info={info("oauth:tiktok_client_secret")} value={values["oauth:tiktok_client_secret"] ?? ""} onChange={set("oauth:tiktok_client_secret")} />
            <Notice tone="warning">
              Tant que TikTok n'a pas audité ton application, les vidéos publiées directement sont visibles par toi seul (MyIAStudio bascule
              automatiquement en « Moi uniquement » et te prévient). Le mode « Brouillon » envoie la vidéo dans ta boîte TikTok pour la publier à la main.
            </Notice>
          </div>
        </div>
      </Card>

      <Card>
        <CardHeader icon={<PlatformIcon platform="instagram" className="size-5" />} title="Instagram — application Meta" subtitle="API Instagram avec connexion Facebook (compte pro relié à une Page)." />
        <div className="grid gap-5 p-5 lg:grid-cols-2">
          <Steps>
            <li>
              Ton compte Instagram doit être <b>professionnel</b> (Créateur ou Entreprise) et relié à une <b>Page Facebook</b>.
            </li>
            <li>
              Sur <Ext href="https://developers.facebook.com/apps/creation/">developers.facebook.com</Ext>, crée une app de type <b>Entreprise</b> avec
              le cas d'usage Instagram / gestion de Page, puis ajoute le produit <b>Facebook Login</b>.
            </li>
            <li>Dans Facebook Login → Paramètres, ajoute cette URI de redirection OAuth valide :</li>
            <CopyLine value={META_REDIRECT} />
            <li>En mode développement, ajoute-toi (et tes amis) dans Rôles de l'app → Testeurs.</li>
            <li>Copie l'ID de l'app et la clé secrète (Paramètres → Général).</li>
          </Steps>
          <div className="grid content-start gap-3">
            <Field label="ID de l'app">
              <Input value={apps.metaAppId} onChange={(e) => setApps({ ...apps, metaAppId: e.target.value })} placeholder="123456789012345" spellCheck={false} />
            </Field>
            <SecretField label="Clé secrète de l'app" info={info("oauth:meta_app_secret")} value={values["oauth:meta_app_secret"] ?? ""} onChange={set("oauth:meta_app_secret")} />
            <Field label="ID de configuration (facultatif)" hint="Uniquement si ton app utilise « Facebook Login for Business » : la configuration remplace alors la liste des autorisations.">
              <Input value={apps.metaConfigId} onChange={(e) => setApps({ ...apps, metaConfigId: e.target.value })} spellCheck={false} />
            </Field>
          </div>
        </div>
      </Card>

      <div className="flex justify-end">
        <Button variant="primary" loading={busy} onClick={save} icon={<Save className="size-4" />}>
          Enregistrer les applications
        </Button>
      </div>
    </div>
  );
}
