# MyIAStudio

Studio de création vidéo par IA, à installer sur ton ordinateur (Windows, macOS, Linux).

Tu donnes des exemples (vidéos, liens YouTube, images, textes) et des sujets. MyIAStudio s'occupe du reste :

1. il écrit le script ;
2. il génère la voix avec ElevenLabs ;
3. il crée les visuels et les sous-titres ;
4. il monte la vidéo ;
5. il la publie sur YouTube, TikTok et Instagram, tout de suite ou à la date et l'heure choisies.

Pas de serveur ni d'abonnement MyIAStudio : tout tourne en local avec **tes** clés API.

---

## Sommaire

- [Fonctionnalités](#fonctionnalités)
- [Installation](#installation)
- [Premier démarrage](#premier-démarrage)
- [Publication sur YouTube, TikTok et Instagram](#publication-sur-youtube-tiktok-et-instagram)
- [Créer une vidéo](#créer-une-vidéo)
- [Partager avec tes amis](#partager-avec-tes-amis)
- [Développement](#développement)
- [Publier une nouvelle version](#publier-une-nouvelle-version)
- [Confidentialité](#confidentialité)
- [Dépannage](#dépannage)

---

## Fonctionnalités

### Styles & références
- Tu crées un style (ex. « Faits historiques », « Motivation ») avec des exemples : fichiers vidéo, liens YouTube, images, audios, scripts.
- L'IA les analyse et en tire un guide de style : ton, structure, rythme, accroche, type de visuels.
- Avec Gemini, les vidéos et les liens YouTube sont regardés directement. Avec un autre modèle, l'audio est transcrit (Whisper, ElevenLabs Scribe ou Gemini).

### Création automatique
- Un ou plusieurs sujets, plusieurs variantes par sujet, des consignes libres.
- Une file d'attente qui génère plusieurs vidéos à la suite (ou en parallèle).
- Si tu veux, la génération s'arrête après le script pour que tu le valides.

### Un modèle différent pour chaque tâche

| Tâche | Choix possibles |
|---|---|
| Analyse, script, titre et hashtags | Claude (Anthropic), GPT (OpenAI) ou Gemini (Google), au choix pour chaque tâche |
| Voix | ElevenLabs, toujours. Choix de la voix, du modèle (Multilingual v2, Flash, v3...) et des réglages |
| Visuels | Images IA animées (Gemini / Imagen, OpenAI), vidéos IA (Google Veo, fal.ai : Kling, Hailuo, Seedance, Wan...), vidéos libres de droits Pexels, ou tes propres fichiers |
| Sous-titres | Mot à mot (style karaoké), synchronisés sur la voix. Police, couleurs, position et nombre de mots réglables |

Chaque réglage existe en trois niveaux : par défaut, par style et pour chaque vidéo.

### Voix ElevenLabs multi-comptes
- Ajoute plusieurs comptes ou clés.
- Quand les crédits du premier sont épuisés, MyIAStudio passe tout seul au suivant.

### Prompts modifiables
- Les instructions données à l'IA (script, analyse, titres) sont éditables pour changer de style, de ton ou de structure.

### Montage
- FFmpeg assemble les scènes : effet Ken Burns sur les images, voix, musique de fond optionnelle et sous-titres gravés.
- Formats : 9:16 (Shorts, TikTok, Reels), 16:9 ou 1:1.

### Publication
- La même vidéo part sur YouTube, TikTok et Instagram avec le même titre, la même description et les mêmes hashtags par défaut. Tout reste modifiable par plateforme avant de valider.
- Choix de la date et de l'heure, calendrier des publications, nouvel essai automatique en cas de coupure réseau.

### Tableau de bord
- Vidéos en cours, à valider ou terminées.
- Prochaines publications.
- Crédits ElevenLabs restants.
- Liste de ce qui reste à configurer.

---

## Installation

Les installateurs sont sur la page **Releases** de ce dépôt. Le dépôt est privé : il faut y avoir été invité.

### Windows
1. Télécharge `MyIAStudio_x.y.z_x64-setup.exe` et lance-le. L'installation ne demande pas de droits administrateur.
2. Si Windows affiche « Windows a protégé votre ordinateur », clique sur **Informations complémentaires** puis **Exécuter quand même**. Ce message s'affiche parce que l'application n'est pas signée par un certificat payant.

### macOS
1. Télécharge le bon fichier :
   - `MyIAStudio_x.y.z_aarch64.dmg` pour un Mac Apple Silicon (M1, M2, M3, M4...) ;
   - `MyIAStudio_x.y.z_x64.dmg` pour un Mac Intel.
2. Ouvre le `.dmg` et glisse MyIAStudio dans **Applications**.
3. Au premier lancement, macOS affiche : « Apple n'a pas pu confirmer que « MyIAStudio » ne contenait pas de logiciel malveillant… ». C'est normal : l'application n'est pas notarisée par Apple, ce qui demande un compte développeur payant. Pour l'autoriser :
   1. Clique sur **Terminé**, pas sur « Placer dans la corbeille ».
   2. Ouvre **Réglages Système → Confidentialité et sécurité** et descends jusqu'à la section **Sécurité**.
   3. À côté de « MyIAStudio a été bloqué… », clique sur **Ouvrir quand même**. Confirme avec ton mot de passe ou Touch ID, puis clique encore sur **Ouvrir quand même**.

   Le bouton reste disponible environ une heure après la tentative d'ouverture. Passé ce délai, relance l'application puis retourne dans les réglages. Il faut refaire ces étapes après chaque nouvelle version téléchargée.
4. Autre solution, valable aussi si macOS indique que l'application est « endommagée » : lance une fois cette commande dans le Terminal, puis rouvre l'application.

```bash
xattr -cr /Applications/MyIAStudio.app
```

### Linux
- Utilise l'AppImage, le `.deb` ou le `.rpm`.
- Il faut FFmpeg : celui de ta distribution, ou le bouton **Réglages → FFmpeg → Télécharger automatiquement**.

---

## Premier démarrage

Le **tableau de bord** affiche ce qu'il reste à configurer. Compte environ 10 minutes, hors publication.

### 1. Clés API (page « Modèles IA & clés »)

> ⚠️ Un abonnement ChatGPT Plus, Claude Pro ou Gemini Advanced **ne fonctionne pas** ici. Il faut une **clé API**, facturée à l'usage. Pour le texte, une vidéo coûte en général quelques centimes.

| Fournisseur | Sert à | Où obtenir la clé |
|---|---|---|
| Anthropic (Claude) | Scripts et analyses | https://console.anthropic.com/settings/keys |
| OpenAI (GPT) | Scripts, images IA, transcription Whisper | https://platform.openai.com/api-keys |
| Google Gemini | Scripts, analyse vidéo/YouTube, images, vidéos Veo. Offre gratuite limitée | https://aistudio.google.com/apikey |
| fal.ai | Vidéos IA (Kling, Hailuo, Seedance, Wan...) et images Flux | https://fal.ai/dashboard/keys |
| Pexels | Vidéos réelles libres de droits (gratuit) | https://www.pexels.com/api/ |

- Une seule clé de modèle de texte suffit pour commencer. **Gemini** est le plus polyvalent : il a une offre gratuite et regarde les vidéos.
- Les **vidéos IA** (Veo, Kling...) coûtent nettement plus cher que les images animées. Commence avec les images, puis compare.
- Le bouton **Tester** vérifie chaque clé.

### 2. Voix (page « Voix ElevenLabs »)
1. Crée une clé sur https://elevenlabs.io/app/settings/api-keys avec les accès **Text to Speech**, **Voices (lecture)** et **User (lecture)**. Ajoute **Speech to Text** si tu utilises Scribe pour la transcription.
2. Ajoute-la dans MyIAStudio. Tu peux ajouter d'autres comptes ensuite : l'ordre de la liste fixe la priorité, et l'application bascule toute seule quand un compte n'a plus de crédits.
3. Choisis ta voix par défaut et écoute les échantillons.

> ⚠️ **À savoir sur les comptes gratuits.** ElevenLabs interdit de créer plusieurs comptes gratuits pour cumuler les crédits. Ses systèmes détectent cet usage (« unusual activity ») et peuvent couper l'offre gratuite de tous les comptes concernés. L'offre gratuite est aussi réservée à un usage **non commercial** et demande de citer ElevenLabs. Pour des vidéos monétisées, prends un abonnement payant. Le multi-comptes sert alors à enchaîner plusieurs comptes payants, ou des comptes prêtés par des amis.

### 3. FFmpeg (page « Réglages »)
- Windows et macOS : FFmpeg est déjà inclus.
- Linux : clique sur **Télécharger automatiquement** si besoin.

---

## Publication sur YouTube, TikTok et Instagram

MyIAStudio n'a pas de serveur. Pour publier, chaque plateforme demande donc une **application développeur** à ton nom. C'est gratuit et à faire une seule fois.

L'application te guide pas à pas dans **Publication → Applications développeur**. Le résumé ci-dessous en reprend les étapes.

### YouTube (Google Cloud)
1. Crée un projet sur https://console.cloud.google.com/projectcreate.
2. Active l'**API YouTube Data v3**.
3. Configure l'**écran de consentement OAuth** :
   - type **Externe** ;
   - ajoute ton adresse Gmail, et celles de tes amis, dans les **utilisateurs test**.
4. Va dans **Identifiants → Créer un ID client OAuth** et choisis le type **Application de bureau**. Aucune URL de redirection n'est à saisir.
5. Colle l'**ID client** et le **code secret** dans MyIAStudio, puis connecte ta chaîne (onglet **Comptes**).

À savoir :
- Tant que le projet est « en test », la connexion expire au bout de **7 jours**. Il suffit de cliquer sur « Reconnecter ».
- YouTube passe en **privé** les vidéos envoyées par un projet non audité. Pour publier en public automatiquement, demande l'audit gratuit « YouTube API Services ». Sinon, repasse la vidéo en public dans YouTube Studio.
- Le quota gratuit de l'API limite le nombre d'envois par jour, à quelques vidéos.

### TikTok
1. Crée une application sur https://developers.tiktok.com/apps (plateforme **Desktop**).
2. Ajoute les produits :
   - **Login Kit** ;
   - **Content Posting API**, en activant **Direct Post** ;
   - avec les autorisations `user.info.basic`, `video.upload` et `video.publish`.
3. Dans Login Kit, enregistre exactement cette adresse de redirection, sans oublier le `/` final :

   ```text
   http://127.0.0.1:3455/callback/
   ```

4. Ajoute ton compte TikTok, et ceux de tes amis, comme utilisateurs cibles du **Sandbox**, ou soumets l'application à la validation.
5. Colle la **Client key** et le **Client secret** dans MyIAStudio.

Tant que TikTok n'a pas audité l'application, les vidéos publiées directement ne sont **visibles que par toi**. MyIAStudio bascule alors automatiquement en « Moi uniquement » et te prévient.

Autre option : le mode **Brouillon**. La vidéo arrive dans ta boîte TikTok et tu la publies à la main depuis l'application TikTok.

### Instagram (Meta)
1. Ton compte Instagram doit être **professionnel** (Créateur ou Entreprise) et **relié à une Page Facebook**.
2. Crée une app de type **Entreprise** sur https://developers.facebook.com/apps/creation/ et ajoute le produit **Facebook Login**.
3. Dans **Facebook Login → Paramètres**, ajoute cette URI de redirection OAuth valide :

   ```text
   https://www.facebook.com/connect/login_success.html
   ```

4. En mode développement, ajoute-toi, et tes amis, dans **Rôles de l'app → Testeurs**. Chaque testeur doit accepter l'invitation.
5. Colle l'**ID de l'app** et la **clé secrète** (Paramètres → Général) dans MyIAStudio.
6. Clique sur **Connecter via Facebook** et coche la Page reliée à ton compte Instagram.

Autre option : **Avec un jeton**. Colle un jeton d'accès Instagram généré dans le tableau de bord Meta. Il est renouvelé automatiquement.

### Programmation des publications

| Plateforme | Ce qu'il faut à l'heure prévue |
|---|---|
| YouTube | Rien. La vidéo est envoyée tout de suite et YouTube la met en ligne à l'heure choisie, même si ton ordinateur est éteint (option « Programmation par YouTube », active par défaut). |
| TikTok, Instagram | MyIAStudio doit être **ouvert ou réduit dans la zone de notification**. Fermer la fenêtre réduit l'application sans la quitter. Si l'ordinateur était éteint, les publications en retard partent au démarrage suivant. Astuce : active **Réglages → Lancer MyIAStudio au démarrage**. |

---

## Créer une vidéo

1. **Styles & références** : crée un style, ajoute tes exemples, puis clique sur **Analyser avec l'IA**.
2. **Nouvelle vidéo** :
   - choisis le style ;
   - écris un ou plusieurs sujets (un par ligne) ;
   - ajoute des consignes si besoin ;
   - choisis le nombre de variantes ;
   - change, si tu veux, les modèles, la voix, les visuels ou les sous-titres pour cette fois.
3. **Validation du script** (si l'option est active) :
   - relis et corrige les scènes : narration, description des visuels, texte à l'écran ;
   - puis clique sur **Valider le script et générer**.
4. La voix, les visuels, les sous-titres et le montage s'enchaînent. Depuis la fiche du projet, tu peux régénérer une scène, une étape ou les métadonnées.
5. **Publier** :
   - choisis les comptes ;
   - vérifie le titre, la description et les hashtags (identiques partout par défaut, ou spécifiques à une plateforme) ;
   - choisis « tout de suite » ou une date.

Les vidéos sont enregistrées dans **Vidéos/MyIAStudio**, un sous-dossier par projet. Le dossier se change dans les réglages.

### Changer de style ou de thème
- **Page Prompts** : modifie les instructions de l'IA. Les variables `{{topic}}`, `{{style}}`, `{{duration}}`... sont remplacées automatiquement, et le bouton « Original » restaure la version d'origine.
- **Styles** : un style par type de chaîne, chacun avec ses propres modèles, voix, visuels et sous-titres.

---

## Partager avec tes amis

1. **Invite-les** sur ce dépôt privé (Settings → Collaborators). Ils téléchargent les installateurs depuis **Releases**.
2. **Clés API et ElevenLabs** : chacun saisit les siennes dans son application.
3. **Publication**, deux possibilités :
   - chacun crée ses propres applications développeur ;
   - ou tu les ajoutes comme **utilisateurs test / testeurs** dans tes applications Google, TikTok et Meta, et tu leur donnes les identifiants et secrets. Ne fais cela qu'avec des personnes de confiance.

---

## Développement

### Technologies
- **Application** : [Tauri 2](https://v2.tauri.app/) avec un cœur en **Rust**. Il gère la génération, les API, le montage FFmpeg, la publication et le planificateur.
- **Interface** : **React 19 + TypeScript + Tailwind CSS 4** (Vite). Le style « Liquid Glass » est défini dans `src/index.css` : fond aurore, matériaux en verre, boutons et champs. Il respecte les options système « Réduire les animations » et « Réduire la transparence ».
- **Données** : **SQLite** locale. Les secrets sont chiffrés en AES-256-GCM.
- **Taille** : l'installateur pèse environ 10 Mo, plus FFmpeg. Il utilise le moteur web du système (WebView2 sous Windows, WebKit sous macOS).

### Prérequis
- [Node.js](https://nodejs.org/) 22 ou plus récent.
- [Rust](https://rustup.rs/), version stable.
- Les [prérequis Tauri](https://v2.tauri.app/start/prerequisites/) de ton système : Visual Studio Build Tools et WebView2 sous Windows, Xcode Command Line Tools sous macOS, webkit2gtk sous Linux.

### Commandes

Installer les dépendances :

```bash
npm install
```

Lancer l'application en mode développement :

```bash
npm run app:dev
```

Aperçu de l'interface seule dans un navigateur, avec des données de démonstration :

```bash
npm run dev
```

Tests du moteur Rust :

```bash
cd src-tauri && cargo test
```

Construire l'installateur pour ton système :

```bash
npm run app:build
```

Pour embarquer FFmpeg dans un build local, il faut deux choses :
- placer le binaire dans `src-tauri/binaries/ffmpeg-<cible>`, par exemple `ffmpeg-x86_64-pc-windows-msvc.exe` ;
- ajouter `-- --config src-tauri/tauri.ffmpeg.conf.json` à la commande de build.

Sans ces deux étapes, l'application propose de télécharger FFmpeg au premier lancement.

### Organisation du code

```text
src/                     Interface React
  pages/                 Tableau de bord, création, projets, publication, styles, prompts, modèles, voix, réglages
  components/            Composants (UI, sélecteurs de modèles, fenêtre de publication...)
  lib/                   Appels au moteur (api.ts), types, formats, données de démo (mock.ts)
src-tauri/src/
  commands/              Commandes appelées par l'interface
  pipeline/              Analyse des références → script → voix → visuels → sous-titres → montage
  providers/             Claude, GPT, Gemini, ElevenLabs (multi-comptes), fal.ai, Pexels, visuels
  media/                 FFmpeg (détection, téléchargement, Ken Burns) et sous-titres ASS
  social/                OAuth, YouTube, TikTok, Instagram, planificateur des publications
  db.rs, models.rs       Base SQLite
  vault.rs               Coffre-fort chiffré des clés
  prompts.rs             Prompts par défaut (modifiables dans l'application)
.github/workflows/       CI (vérifications) et Release (installateurs Windows, macOS, Linux)
```

---

## Publier une nouvelle version

1. Change le numéro de version dans `package.json`, `src-tauri/tauri.conf.json` et `src-tauri/Cargo.toml`, puis pousse sur GitHub.
2. Va dans l'onglet **Actions → Release → Run workflow**. Tu peux aussi pousser un tag `vX.Y.Z`.
3. Au bout d'environ 20 minutes, la release `vX.Y.Z` apparaît avec les installateurs Windows, macOS (Apple Silicon et Intel) et Linux.

Sur un dépôt privé, les minutes GitHub Actions sont limitées par mois, et les minutes macOS comptent 10 fois. Lance donc une release seulement quand c'est utile.

---

## Confidentialité

- **Où sont les données** : tout reste sur ton ordinateur, dans le dossier de données de l'application et le dossier des vidéos :
  - Windows : `%APPDATA%\com.myiastudio.app`
  - macOS : `~/Library/Application Support/com.myiastudio.app`
  - Linux : `~/.local/share/com.myiastudio.app`
- **Clés et jetons** : ils sont chiffrés (AES-256-GCM).
  - Sous Windows, la clé de chiffrement est rangée dans le Gestionnaire d'identification.
  - Ailleurs, elle est dans un fichier protégé du dossier de données.
- **Réseau** : aucune télémétrie. Les requêtes partent directement vers les services que tu as configurés : fournisseurs d'IA, ElevenLabs, Pexels, YouTube, TikTok, Meta.

---

## Dépannage

| Problème | Solution |
|---|---|
| « FFmpeg introuvable » | Réglages → FFmpeg → **Télécharger automatiquement**. |
| Google : « Accès bloqué » ou « application non validée » | Ajoute ton adresse dans les utilisateurs test du projet. Sur l'écran « Google n'a pas validé cette application », clique sur **Continuer**. |
| YouTube : la vidéo reste privée | Projet non audité : voir [YouTube](#youtube-google-cloud). |
| YouTube : quota dépassé | Le quota se recharge chaque jour (minuit, heure du Pacifique) : clique sur **Réessayer** le lendemain. |
| TikTok : erreur `redirect_uri` | L'adresse enregistrée doit être exactement `http://127.0.0.1:3455/callback/`. |
| TikTok : vidéo visible par toi seul | Application non auditée : voir [TikTok](#tiktok). |
| Instagram : « aucun compte professionnel trouvé » | Passe le compte en professionnel, relie-le à une Page Facebook et coche cette Page pendant la connexion. |
| ElevenLabs : « unusual activity » | Offre gratuite bloquée par ElevenLabs : utilise un compte payant. |
| Publication TikTok / Instagram en retard | L'application était fermée : elle publie au démarrage suivant. Active le lancement au démarrage. |

**Journaux** (à joindre si tu signales un bug) :
- Windows : `%LOCALAPPDATA%\com.myiastudio.app\logs`
- macOS : `~/Library/Logs/com.myiastudio.app`
- Linux : `~/.local/share/com.myiastudio.app/logs`

---

### Licences des composants inclus
- **Polices** : Poppins et Anton (SIL Open Font License).
- **FFmpeg** : binaires statiques du projet [ffmpeg-static](https://github.com/eugeneware/ffmpeg-static), sous licence GPL/LGPL de leurs auteurs.
