import clsx from "clsx";
import { ArrowDown, ArrowUp, ExternalLink, Mic, Pencil, Plus, RefreshCw, Save, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { VoiceEditor } from "../components/pickers";
import { Badge, Button, Card, CardHeader, confirmAction, Empty, Field, IconButton, Input, Modal, Notice, PageHeader, Progress, Spinner, Toggle, toast } from "../components/ui";
import { Stat } from "../components/common";
import { api, errorText } from "../lib/api";
import { formatDate, number, relative, type Tone } from "../lib/format";
import { useAsync, useReloadOn } from "../lib/hooks";
import type { AppSettings, ElevenAccount } from "../lib/types";

const STATUS: Record<ElevenAccount["status"], { label: string; tone: Tone }> = {
  unknown: { label: "Non vérifié", tone: "neutral" },
  ok: { label: "Actif", tone: "success" },
  exhausted: { label: "Crédits épuisés", tone: "warning" },
  blocked: { label: "Bloqué par ElevenLabs", tone: "danger" },
  invalid: { label: "Clé invalide", tone: "danger" },
  error: { label: "Erreur", tone: "danger" },
};

const remaining = (a: ElevenAccount) => Math.max(0, a.characterLimit - a.characterCount);
const usable = (a: ElevenAccount) => a.enabled && (a.status === "ok" || a.status === "unknown") && (a.characterLimit === 0 || remaining(a) > 0);

function AccountDialog({ account, open, onClose }: { account: ElevenAccount | null; open: boolean; onClose: () => void }) {
  const [label, setLabel] = useState("");
  const [email, setEmail] = useState("");
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setLabel(account?.label ?? "");
    setEmail(account?.email ?? "");
    setKey("");
  }, [open, account]);

  const submit = async () => {
    if (!account && !key.trim()) {
      toast("Colle la clé API du compte.", "warning");
      return;
    }
    setBusy(true);
    try {
      const name = label.trim() || email.trim() || "Compte ElevenLabs";
      const saved = account
        ? await api.updateEleven(account.id, name, email.trim(), account.enabled, key.trim() || null)
        : await api.addEleven(name, email.trim(), key.trim());
      if (saved.status === "ok") toast(`Compte « ${saved.label} » prêt : ${number(remaining(saved))} crédits disponibles.`, "success");
      else toast(`Compte enregistré, mais : ${saved.lastError ?? STATUS[saved.status].label}`, "warning");
      onClose();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={account ? `Modifier « ${account.label} »` : "Ajouter un compte ElevenLabs"}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" loading={busy} onClick={submit}>
            {account ? "Enregistrer" : "Ajouter et vérifier"}
          </Button>
        </>
      }
    >
      <div className="grid gap-4">
        <Field label="Nom (pour t'y retrouver)">
          <Input value={label} onChange={(e) => setLabel(e.target.value)} placeholder="Compte principal" autoFocus />
        </Field>
        <Field label="E-mail du compte (facultatif, simple repère)">
          <Input type="email" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="moi@exemple.com" />
        </Field>
        <Field
          label={account ? "Nouvelle clé API (laisser vide pour garder l'actuelle)" : "Clé API"}
          hint={
            <>
              Sur elevenlabs.io : Developers → API Keys → Create. Accès nécessaires : Text to Speech, Voices (lecture) et User (lecture, pour suivre les crédits) ; Speech to Text si tu utilises Scribe.{" "}
              <button type="button" className="text-accent hover:underline" onClick={() => api.openUrl("https://elevenlabs.io/app/settings/api-keys")}>
                Ouvrir la page des clés
              </button>
            </>
          }
        >
          <Input type="password" value={key} onChange={(e) => setKey(e.target.value)} placeholder="sk_..." autoComplete="off" spellCheck={false} />
        </Field>
      </div>
    </Modal>
  );
}

function AccountRow({
  a,
  index,
  count,
  active,
  onMove,
  onEdit,
}: {
  a: ElevenAccount;
  index: number;
  count: number;
  active: boolean;
  onMove: (dir: -1 | 1) => void;
  onEdit: () => void;
}) {
  const [busy, setBusy] = useState<string | null>(null);
  const run = async (what: string, fn: () => Promise<unknown>) => {
    setBusy(what);
    try {
      await fn();
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setBusy(null);
    }
  };
  const st = STATUS[a.status] ?? STATUS.unknown;
  const used = a.characterLimit > 0 ? a.characterCount / a.characterLimit : 0;

  return (
    <div className={clsx("grid items-center gap-4 px-5 py-4 md:grid-cols-[auto_1.3fr_1.4fr_auto]", !a.enabled && "opacity-60")}>
      <div className="flex flex-col items-center">
        <IconButton label="Monter (prioritaire)" disabled={index === 0} onClick={() => onMove(-1)} className="size-6">
          <ArrowUp className="size-3.5" />
        </IconButton>
        <span className="font-mono text-xs text-ink-3">{index + 1}</span>
        <IconButton label="Descendre" disabled={index === count - 1} onClick={() => onMove(1)} className="size-6">
          <ArrowDown className="size-3.5" />
        </IconButton>
      </div>

      <div className="min-w-0">
        <div className="flex flex-wrap items-center gap-2">
          <span className="truncate font-medium text-ink">{a.label}</span>
          <Badge tone={st.tone}>{st.label}</Badge>
          {active && <Badge tone="info">Utilisé en ce moment</Badge>}
          {a.tier && <span className="text-xs text-ink-3">offre {a.tier}</span>}
        </div>
        {a.email && <p className="truncate text-xs text-ink-3">{a.email}</p>}
        {a.lastError && a.status !== "ok" && <p className="mt-1 line-clamp-2 text-xs text-amber-300/90 selectable">{a.lastError}</p>}
      </div>

      <div className="min-w-0">
        {a.characterLimit > 0 ? (
          <>
            <div className="mb-1.5 flex justify-between text-xs">
              <span className="text-ink-2">
                <b className="text-ink">{number(remaining(a))}</b> crédits restants
              </span>
              <span className="text-ink-3">
                {number(a.characterCount)} / {number(a.characterLimit)}
              </span>
            </div>
            <Progress value={used} tone={used >= 0.95 ? "bad" : "accent"} />
            <p className="mt-1 text-xs text-ink-3">
              {a.resetAt ? `Recharge ${relative(a.resetAt)} (${formatDate(a.resetAt)})` : ""}
              {a.lastCheckedAt ? ` · vérifié ${relative(a.lastCheckedAt)}` : ""}
            </p>
          </>
        ) : (
          <p className="text-xs text-ink-3">{a.lastCheckedAt ? "Quota inconnu" : "Pas encore vérifié"}</p>
        )}
      </div>

      <div className="flex items-center gap-1">
        <Toggle checked={a.enabled} onChange={(enabled) => run("toggle", () => api.updateEleven(a.id, a.label, a.email, enabled, null))} />
        <IconButton label="Revérifier les crédits" onClick={() => run("check", () => api.recheckEleven(a.id))} disabled={busy !== null}>
          <RefreshCw className={clsx("size-4", busy === "check" && "animate-spin")} />
        </IconButton>
        <IconButton label="Modifier" onClick={onEdit}>
          <Pencil className="size-4" />
        </IconButton>
        <IconButton
          label="Supprimer"
          onClick={async () => {
            if (!(await confirmAction(`Supprimer le compte « ${a.label} » de MyIAStudio ? (le compte ElevenLabs lui-même n'est pas touché)`))) return;
            await run("delete", () => api.deleteEleven(a.id));
          }}
        >
          <Trash2 className="size-4" />
        </IconButton>
      </div>
    </div>
  );
}

export default function Voices() {
  const accounts = useAsync(() => api.listEleven());
  const loaded = useAsync(() => api.getSettings());
  const [s, setS] = useState<AppSettings | null>(null);
  const [dialog, setDialog] = useState<{ open: boolean; account: ElevenAccount | null }>({ open: false, account: null });
  const [refreshing, setRefreshing] = useState(false);
  const [saving, setSaving] = useState(false);
  useReloadOn(["eleven-updated"], () => void accounts.reload());
  useEffect(() => {
    if (loaded.data) setS(loaded.data);
  }, [loaded.data]);

  const list = accounts.data ?? [];
  const usableList = list.filter(usable);
  const total = usableList.reduce((n, a) => n + remaining(a), 0);
  const activeId = usableList[0]?.id;

  const move = async (i: number, dir: -1 | 1) => {
    const ids = list.map((a) => a.id);
    const j = i + dir;
    if (j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    try {
      accounts.setData(await api.reorderEleven(ids));
    } catch (e) {
      toast(errorText(e), "danger");
    }
  };

  const refreshAll = async () => {
    setRefreshing(true);
    try {
      accounts.setData(await api.refreshEleven());
      toast("Crédits mis à jour", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setRefreshing(false);
    }
  };

  const saveVoice = async () => {
    if (!s) return;
    setSaving(true);
    try {
      setS(await api.saveSettings(s));
      toast("Voix par défaut enregistrée", "success");
    } catch (e) {
      toast(errorText(e), "danger");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div>
      <PageHeader
        title="Voix ElevenLabs"
        subtitle="Ajoute un ou plusieurs comptes : quand les crédits du premier sont épuisés, MyIAStudio passe automatiquement au suivant, dans l'ordre de la liste."
        actions={
          <>
            <Button onClick={refreshAll} loading={refreshing} disabled={!list.length} icon={<RefreshCw className="size-4" />}>
              Actualiser les crédits
            </Button>
            <Button variant="primary" onClick={() => setDialog({ open: true, account: null })} icon={<Plus className="size-4" />}>
              Ajouter un compte
            </Button>
          </>
        }
      />

      <div className="mb-6 grid gap-4 sm:grid-cols-3">
        <Stat label="Crédits disponibles" value={number(total)} hint="≈ 1 crédit par caractère avec Multilingual v2, moitié moins avec Flash / Turbo" />
        <Stat label="Comptes utilisables" value={`${usableList.length} / ${list.length}`} hint="Activés, valides et avec des crédits" />
        <Stat
          label="Minutes de voix restantes"
          value={`≈ ${Math.floor(total / 900)}`}
          hint="Estimation : environ 900 caractères par minute de narration"
        />
      </div>

      <Card className="mb-6">
        <CardHeader icon={<Mic className="size-5" />} title="Comptes" subtitle="Le premier compte utilisable de la liste sert en priorité. Utilise les flèches pour changer l'ordre." />
        {accounts.loading && !accounts.data ? (
          <Spinner className="m-6 size-6" />
        ) : list.length === 0 ? (
          <Empty
            icon={<Mic className="size-6" />}
            title="Aucun compte ElevenLabs"
            action={
              <Button variant="primary" onClick={() => setDialog({ open: true, account: null })} icon={<Plus className="size-4" />}>
                Ajouter un compte
              </Button>
            }
          >
            Les voix sont toujours générées avec ElevenLabs. Ajoute au moins une clé API.
          </Empty>
        ) : (
          <div className="divide-y divide-line">
            {list.map((a, i) => (
              <AccountRow
                key={a.id}
                a={a}
                index={i}
                count={list.length}
                active={a.id === activeId}
                onMove={(d) => move(i, d)}
                onEdit={() => setDialog({ open: true, account: a })}
              />
            ))}
          </div>
        )}
        <div className="border-t border-line px-5 py-4">
          <Notice tone="warning" title="À savoir sur les comptes gratuits">
            ElevenLabs n'autorise pas la création de plusieurs comptes gratuits par une même personne : ses systèmes repèrent ces usages et peuvent couper
            l'offre gratuite (« unusual activity »), sur un compte ou tous à la fois. L'offre gratuite est aussi réservée à un usage non commercial et
            demande de citer ElevenLabs. Pour des vidéos monétisées ou régulières, un petit abonnement payant est plus sûr ; le système multi-comptes reste utile
            pour enchaîner tes comptes payants ou ceux que des amis te prêtent.
            <button type="button" onClick={() => api.openUrl("https://elevenlabs.io/pricing")} className="ml-1 inline-flex items-center gap-1 text-accent hover:underline">
              Tarifs <ExternalLink className="size-3" />
            </button>
          </Notice>
        </div>
      </Card>

      {s && (
        <Card>
          <CardHeader
            title="Voix par défaut"
            subtitle="Utilisée par les nouvelles vidéos (chaque style et chaque projet peut choisir une autre voix)."
            actions={
              <Button variant="primary" size="sm" loading={saving} onClick={saveVoice} icon={<Save className="size-3.5" />}>
                Enregistrer
              </Button>
            }
          />
          <div className="p-5">
            {list.length === 0 ? (
              <Notice>Ajoute un compte pour charger la liste des voix disponibles.</Notice>
            ) : (
              <VoiceEditor value={s.voice} onChange={(voice) => setS({ ...s, voice })} />
            )}
          </div>
        </Card>
      )}

      <AccountDialog open={dialog.open} account={dialog.account} onClose={() => setDialog({ open: false, account: null })} />
    </div>
  );
}
