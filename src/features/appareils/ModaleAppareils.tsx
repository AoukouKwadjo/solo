import { useCallback, useEffect, useState } from "react";
import { Download, Smartphone, Trash2 } from "lucide-react";

import { Button, Dialog, DialogBody, DialogContent, DialogFooter, TextInput } from "../../components/ui";
import { appareilsApi } from "../../lib/bridge-api";
import { useAppareilsStore } from "../../stores/appareils";
import { useNotificationsStore } from "../../stores/notifications";
import type { ApkMobile, Appareil } from "../../types";

/** Ancienneté lisible d'une date ISO. */
function depuis(iso: string | null): string {
  if (!iso) return "jamais";
  const s = Math.floor((Date.now() - new Date(iso).getTime()) / 1000);
  if (s < 90) return "à l'instant";
  if (s < 3600) return `il y a ${Math.floor(s / 60)} min`;
  if (s < 86_400) return `il y a ${Math.floor(s / 3600)} h`;
  return `il y a ${Math.floor(s / 86_400)} j`;
}

/** Le QR code d'une adresse. Chargé à la demande : la bibliothèque ne pèse que
 *  sur cette modale. */
async function imageQr(adresse: string): Promise<string> {
  const QRCode = await import("qrcode");
  return QRCode.toDataURL(adresse, { margin: 1, width: 280 });
}

/** Un QR code affiché : l'image, et ce qu'il faut en faire. */
interface QrAffiche {
  image: string;
  titre: string;
  consigne: string;
}

/** « Mes appareils » : jumeler un téléphone (QR code), voir quand chacun a servi,
 *  révoquer. Montée une fois dans le bureau (`ProjectsDesktop`).
 *
 *  Le QR code porte l'adresse Tailscale de la machine et le jeton de l'appareil.
 *  Il n'est montré qu'**une fois** : fermer la modale l'efface, et la base n'a
 *  gardé que l'empreinte du jeton — un QR perdu se remplace par un nouveau
 *  jumelage, pas en le réaffichant. */
export function ModaleAppareils() {
  const ouverte = useAppareilsStore((s) => s.ouverte);
  const fermer = useAppareilsStore((s) => s.fermer);
  const notifier = useNotificationsStore((s) => s.notifier);

  const [appareils, setAppareils] = useState<Appareil[]>([]);
  const [tailscale, setTailscale] = useState<string | null>(null);
  const [apk, setApk] = useState<ApkMobile | null>(null);
  const [nom, setNom] = useState("Mon téléphone");
  const [qr, setQr] = useState<QrAffiche | null>(null);
  const [encours, setEncours] = useState(false);

  const charger = useCallback(
    () =>
      appareilsApi
        .lister()
        .then((r) => {
          setAppareils(r.appareils);
          setTailscale(r.tailscale);
          setApk(r.apk);
        })
        .catch((e) => notifier(String(e), "erreur")),
    [notifier],
  );

  useEffect(() => {
    if (ouverte) void charger();
    else setQr(null);
  }, [ouverte, charger]);

  const jumeler = async () => {
    setEncours(true);
    try {
      const r = await appareilsApi.jumeler(nom);
      setQr({
        image: await imageQr(r.adresse),
        titre: `Scanne avec « ${r.appareil.nom} »`,
        consigne:
          "Depuis l'app Solo (Scanner le QR code), ou avec l'appareil photo pour Solo dans le navigateur. Le téléphone doit être connecté au même compte Tailscale. Ce code n'est montré qu'une fois : il contient la clé d'accès du téléphone. Une fois scanné, ferme cette fenêtre.",
      });
      await charger();
    } catch (e) {
      notifier(String(e), "erreur");
    } finally {
      setEncours(false);
    }
  };

  const revoquer = async (a: Appareil) => {
    try {
      await appareilsApi.revoquer(a.id);
      notifier(`« ${a.nom} » n'a plus accès à Solo.`, "succes");
      await charger();
    } catch (e) {
      notifier(String(e), "erreur");
    }
  };

  const montrerApk = async (adresse: string) => {
    try {
      setQr({
        image: await imageQr(adresse),
        titre: "Scanne avec l'appareil photo du téléphone",
        consigne:
          "Le téléphone télécharge l'app par Tailscale. Ouvre le fichier reçu ; Android demandera d'autoriser l'installation depuis le navigateur. Puis, dans l'app, « Scanner le QR code » d'un nouveau jumelage.",
      });
    } catch (e) {
      notifier(String(e), "erreur");
    }
  };

  const actifs = appareils.filter((a) => !a.revoque_le);

  return (
    <Dialog open={ouverte} onOpenChange={(o) => !o && fermer()}>
      {ouverte && (
        <DialogContent
          titre="Mes appareils"
          description="Consulter Solo depuis ton téléphone, par ton réseau privé Tailscale."
        >
          <DialogBody className="space-y-5 text-sm">
            {qr ? (
              <div className="flex flex-col items-center gap-3 text-center">
                <img
                  src={qr.image}
                  alt="QR code de jumelage"
                  className="h-64 w-64 border border-bord bg-white p-2"
                />
                <p className="font-semibold text-fg">{qr.titre}</p>
                <p className="max-w-sm text-xs text-muted">{qr.consigne}</p>
              </div>
            ) : (
              <section className="space-y-2">
                <h4 className="font-semibold text-fg">Jumeler un téléphone</h4>
                {tailscale ? (
                  <>
                    <p className="text-xs text-muted">
                      Tailscale actif sur cette machine ({tailscale}). Le téléphone pourra
                      consulter tes projets et répondre aux questions ; il ne pourra rien lancer,
                      ni lire un secret, ni parcourir le disque.
                    </p>
                    <div className="flex items-center gap-2">
                      <TextInput
                        className="min-w-0 flex-1"
                        sizing="sm"
                        value={nom}
                        onChange={(e) => setNom(e.target.value)}
                        aria-label="Nom de l'appareil"
                      />
                      <Button color="indigo" size="sm" onClick={jumeler} disabled={encours || !nom.trim()}>
                        <Smartphone className="mr-1.5 h-4 w-4" />
                        Afficher le QR code
                      </Button>
                    </div>
                  </>
                ) : (
                  <p className="border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900 dark:border-amber-800 dark:bg-amber-950 dark:text-amber-200">
                    Tailscale n'est pas actif sur cette machine. Installe-le
                    (tailscale.com/download), connecte-toi, fais de même sur le téléphone avec le
                    même compte, puis rouvre cette fenêtre.
                  </p>
                )}
              </section>
            )}

            {!qr && tailscale && (
              <section className="space-y-2">
                <h4 className="font-semibold text-fg">Installer l'app Android</h4>
                {!apk ? (
                  <p className="text-xs text-muted">
                    Pas encore construite : dans le dépôt de Solo, <code>npm run mobile:apk</code>.
                  </p>
                ) : actifs.length === 0 ? (
                  <p className="text-xs text-muted">
                    Jumelle d'abord ce téléphone (ci-dessus) : la porte réseau ne s'ouvre que pour
                    un appareil jumelé, et c'est par elle que l'app se télécharge.
                  </p>
                ) : (
                  <div className="flex flex-wrap items-center gap-3">
                    <p className="min-w-0 flex-1 text-xs text-muted max-md:basis-full">
                      Construite{" "}
                      {apk.modifie ? depuis(new Date(apk.modifie).toISOString()) : ""} ·{" "}
                      {(apk.taille / 1_048_576).toFixed(0)} Mo. Téléchargée par Tailscale, sans
                      passer par un magasin d'applications.
                    </p>
                    {apk.adresse && (
                      <Button color="light" size="sm" onClick={() => apk.adresse && void montrerApk(apk.adresse)}>
                        <Download className="mr-1.5 h-4 w-4" />
                        QR de téléchargement
                      </Button>
                    )}
                  </div>
                )}
              </section>
            )}

            <section className="space-y-2">
              <h4 className="font-semibold text-fg">
                Appareils jumelés {actifs.length > 0 && <span className="text-muted">({actifs.length})</span>}
              </h4>
              {appareils.length === 0 ? (
                <p className="text-xs text-muted">
                  Aucun. Tant qu'aucun appareil n'est jumelé, Solo n'écoute pas sur le réseau.
                </p>
              ) : (
                <ul className="divide-y divide-bord border border-bord">
                  {appareils.map((a) => (
                    <li key={a.id} className={`flex flex-wrap items-center gap-3 px-3 py-2 ${a.revoque_le ? "opacity-50" : ""}`}>
                      <Smartphone className="h-4 w-4 shrink-0 text-muted" />
                      <div className="min-w-0 flex-1 max-md:min-w-[calc(100%-1.75rem)]">
                        <p className="truncate font-medium text-fg">{a.nom}</p>
                        <p className="text-xs text-muted">
                          {a.revoque_le
                            ? `révoqué ${depuis(a.revoque_le)}`
                            : `jumelé ${depuis(a.cree_le)} · vu ${depuis(a.vu_le)}`}
                        </p>
                      </div>
                      {!a.revoque_le && (
                        <Button color="light" size="xs" onClick={() => void revoquer(a)}>
                          <Trash2 className="mr-1 h-3.5 w-3.5" />
                          Révoquer
                        </Button>
                      )}
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </DialogBody>
          <DialogFooter>
            {qr && (
              <Button color="light" size="sm" onClick={() => setQr(null)}>
                Retour
              </Button>
            )}
            <Button color="light" size="sm" onClick={fermer}>
              Fermer
            </Button>
          </DialogFooter>
        </DialogContent>
      )}
    </Dialog>
  );
}
