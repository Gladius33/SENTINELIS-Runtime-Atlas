import type { Translate } from './industrial'

// Match backend messages without changing the exported evidence.
const translations = new Map([
  [
    'Non-atomic observations; PID/TID continuity is not established.',
    'Observations non atomiques. Continuité des PID/TID non établie.',
  ],
  [
    'Abilities and other unparsed probes remain raw evidence; no complete IPC or privilege graph claimed.',
    'Les capacités et les autres relevés non analysés restent des preuves brutes. Les graphes IPC et des privilèges sont partiels.',
  ],
  ['Conflicting PID rows excluded.', 'Lignes PID contradictoires exclues.'],
  ['Conflicting family rows excluded.', 'Lignes de filiation contradictoires exclues.'],
  ['Conflicting thread rows excluded.', 'Lignes de threads contradictoires exclues.'],
  [
    'Channel probe succeeded but no recognized channel rows decoded.',
    'Collecte des canaux réussie. Aucune ligne de canal reconnue.',
  ],
  [
    'File probe succeeded but no recognized descriptor rows decoded.',
    'Collecte des fichiers réussie. Aucune ligne de descripteur reconnue.',
  ],
  [
    'Conflicting channel or descriptor reports excluded.',
    'Signalements de canaux ou de descripteurs contradictoires exclus.',
  ],
  [
    'Same endpoint label does not prove same machine or boot; PID/TID reuse and missing visibility prevent lifecycle claims. Missing is not terminated.',
    'Un libellé identique ne garantit ni la même machine ni le même démarrage. La réutilisation des PID/TID et la visibilité partielle empêchent de déduire le cycle de vie. Une absence ne prouve pas un arrêt.',
  ],
  [
    'Reported boot time differs; do not correlate incarnations.',
    'Heure de démarrage différente. Ne pas corréler ces instances.',
  ],
  [
    'Non-atomic snapshot; permissions and process churn may hide data.',
    'Instantané non atomique. Les permissions et le renouvellement des processus peuvent masquer des données.',
  ],
  ['No reliable process rows decoded.', 'Aucune ligne de processus fiable décodée.'],
  [
    'Target timeout unavailable or unknown; host timeout cannot prove remote termination.',
    'Délai cible indisponible ou inconnu. Le délai hôte ne prouve pas un arrêt distant.',
  ],
  ['One or more probes unavailable or failed.', 'Au moins une sonde est indisponible ou en échec.'],
])
export function warning(message: string, t: Translate) {
  const peer = message.match(/^Blocked peer PID (\d+) not in process snapshot\.$/)
  return t(
    message,
    peer
      ? `PID du pair bloqué ${peer[1]} absent du relevé des processus.`
      : (translations.get(message) ?? message),
  )
}
