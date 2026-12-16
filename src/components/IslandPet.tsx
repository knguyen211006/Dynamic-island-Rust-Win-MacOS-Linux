import type { AppSettings } from '../types';

interface Props {
  petType: AppSettings['petType'];
  displayStyle: AppSettings['displayStyle'];
  playing?: boolean;
}

export function IslandPet({ petType, displayStyle, playing }: Props) {
  if (petType === 'none') return null;

  const cls = `island-pet pet-${petType} ${displayStyle === 'notch' ? 'is-notch' : 'is-pill'} ${playing ? 'is-bouncing' : ''}`;

  return (
    <div className={cls} aria-hidden="true">
      {petType === 'puff' && (
        <svg viewBox="0 0 36 28" width="32" height="24">
          <ellipse cx="18" cy="17" rx="13" ry="10" fill="#f8fafc" stroke="#cbd5e1" strokeWidth="1.2" />
          <ellipse cx="10" cy="24" rx="3.2" ry="2" fill="#e2e8f0" />
          <ellipse cx="26" cy="24" rx="3.2" ry="2" fill="#e2e8f0" />
          <circle cx="13.5" cy="15.5" r="1.7" fill="#0f172a" className="pet-eye" />
          <circle cx="22.5" cy="15.5" r="1.7" fill="#0f172a" className="pet-eye" />
          <circle cx="10.5" cy="18" r="2" fill="#fda4af" opacity="0.7" />
          <circle cx="25.5" cy="18" r="2" fill="#fda4af" opacity="0.7" />
          <path d="M16.5 18.2 Q18 19.8 19.5 18.2" stroke="#475569" strokeWidth="1.3" fill="none" strokeLinecap="round" />
        </svg>
      )}

      {petType === 'fox' && (
        <svg viewBox="0 0 36 30" width="32" height="26">
          <polygon points="6,13 10,2 15,10" fill="#f97316" />
          <polygon points="30,13 26,2 21,10" fill="#f97316" />
          <polygon points="8,11 10,5 13,10" fill="#fed7aa" />
          <polygon points="28,11 26,5 23,10" fill="#fed7aa" />
          <ellipse cx="18" cy="18" rx="12" ry="9.5" fill="#fb923c" />
          <path d="M8 19 Q18 27 28 19 Q23 26 18 26 Q13 26 8 19 Z" fill="#fff7ed" />
          <circle cx="13.5" cy="17" r="1.6" fill="#0f172a" className="pet-eye" />
          <circle cx="22.5" cy="17" r="1.6" fill="#0f172a" className="pet-eye" />
          <circle cx="18" cy="20" r="1.5" fill="#1e293b" />
        </svg>
      )}

      {petType === 'bear' && (
        <svg viewBox="0 0 36 28" width="32" height="24">
          <circle cx="9" cy="8" r="4.5" fill="#a16207" />
          <circle cx="27" cy="8" r="4.5" fill="#a16207" />
          <circle cx="9" cy="8" r="2.4" fill="#fde68a" />
          <circle cx="27" cy="8" r="2.4" fill="#fde68a" />
          <ellipse cx="18" cy="17" rx="12.5" ry="9.5" fill="#b45309" />
          <ellipse cx="18" cy="20" rx="5.5" ry="4" fill="#fef3c7" />
          <circle cx="13" cy="15.5" r="1.6" fill="#0f172a" className="pet-eye" />
          <circle cx="23" cy="15.5" r="1.6" fill="#0f172a" className="pet-eye" />
          <ellipse cx="18" cy="19" rx="1.8" ry="1.3" fill="#1e293b" />
        </svg>
      )}

      {petType === 'mochi' && (
        <svg viewBox="0 0 36 28" width="32" height="24">
          <path d="M5 23 Q5 8 18 8 Q31 8 31 23 Q31 26 18 26 Q5 26 5 23 Z" fill="#a7f3d0" stroke="#34d399" strokeWidth="1.2" />
          <ellipse cx="18" cy="7.5" rx="3" ry="1.8" fill="#10b981" />
          <circle cx="13.5" cy="16.5" r="1.5" fill="#064e3b" className="pet-eye" />
          <circle cx="22.5" cy="16.5" r="1.5" fill="#064e3b" className="pet-eye" />
          <circle cx="10.5" cy="18.5" r="1.8" fill="#fb7185" opacity="0.55" />
          <circle cx="25.5" cy="18.5" r="1.8" fill="#fb7185" opacity="0.55" />
          <path d="M16.5 19 Q18 20.5 19.5 19" stroke="#065f46" strokeWidth="1.2" fill="none" strokeLinecap="round" />
        </svg>
      )}

      {petType === 'axolotl' && (
        <svg viewBox="0 0 38 28" width="34" height="24">
          <path d="M6 12 L2 9 M6 15 L1.5 15 M6 18 L2.5 21" stroke="#fb7185" strokeWidth="2.2" strokeLinecap="round" />
          <path d="M32 12 L36 9 M32 15 L36.5 15 M32 18 L35.5 21" stroke="#fb7185" strokeWidth="2.2" strokeLinecap="round" />
          <ellipse cx="19" cy="16.5" rx="12.5" ry="9" fill="#fbcfe8" stroke="#f472b6" strokeWidth="1.1" />
          <circle cx="14" cy="15.5" r="1.6" fill="#0f172a" className="pet-eye" />
          <circle cx="24" cy="15.5" r="1.6" fill="#0f172a" className="pet-eye" />
          <path d="M16.5 19 Q19 21 21.5 19" stroke="#be185d" strokeWidth="1.3" fill="none" strokeLinecap="round" />
        </svg>
      )}
    </div>
  );
}
