import { usePresentation } from './presentation'
import type { Asset, Translate } from './industrial'
export function AssetInfo({ asset: a, t }: { asset: Asset; t: Translate }) {
  const presenting = usePresentation()
  return (
    <div className="asset-info">
      {a.vendor !== '-' && (
        <span>
          {a.vendor} · {a.model}
        </span>
      )}
      {a.serial !== '-' && (
        <span>
          {t('Simulated serial', 'Série simulée')} · {a.serial}
        </span>
      )}
      {a.link !== '-' && (
        <span className={a.network ? 'factory-net' : 'factory-bus'}>
          {a.link} ·{' '}
          {a.network
            ? t('Simulated IP', 'IP simulée')
            : t('Local attachment · no IP', 'Raccordement local · sans IP')}{' '}
          · {a.address}
        </span>
      )}
      {a.network && (
        <span>
          {a.port
            ? (presenting ? t('Lab port ', 'Port de test ') : '127.0.0.1:') +
              a.port +
              ' · ' +
              t('LISTEN observed in factory_sockets', 'LISTEN observé dans factory_sockets')
            : t('Test port unverified', 'Port de test non vérifié')}
        </span>
      )}
      {a.live && (
        <span>
          PID {a.live[0]} · tick {a.live[1]} · {t('Synthetic value', 'Valeur synthétique')} {a.live[2]}
        </span>
      )}
      {a.runtime && (
        <span>
          {t(
            'Reported worker PID appears in process scan',
            'PID déclaré présent dans la collecte des processus',
          )}
        </span>
      )}
    </div>
  )
}
