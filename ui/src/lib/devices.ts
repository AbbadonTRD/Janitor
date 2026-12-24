import type { Device, DeviceState } from '../bridge/types.ts';
import { date } from './format.ts';
import type { Said } from './removal.ts';

/** Who knows more. The buttons open their program or page. */
export const WHO: Record<Device['opens'], string> = { adrenalin: 'AMD', amdInstallManager: 'AMD', intel: 'Intel', nvidia: 'NVIDIA', windowsUpdate: 'Windows Update' };

/** Nobody knows whether there is something newer. A device that was taken out needs nothing, its row says so. */
const UNSURE: DeviceState[] = ['couldNotCheck', 'askVendor', 'notChecked'];
export const isUnsure = (d: Device): boolean => UNSURE.includes(d.state);
/** Opening the program of the vendor leads somewhere. */
export const isWorthOpening = (d: Device): boolean => d.state === 'new' || d.state === 'askVendor' || d.state === 'couldNotCheck';

/** The same in a word or two, for the list. */
export function brief(d: Device): Said {
  if (d.state === 'new') return ['devIsNew'];
  if (d.state === 'notFound') return ['devIsMissing'];
  return [isUnsure(d) ? 'devIsUnclear' : d.state === 'current' ? 'devIsCurrent' : 'devIsNothing'];
}

/** What is known about a driver, and never more than that. */
export function say(d: Device): Said {
  const b = WHO[d.opens];
  switch (d.state) {
    case 'current':
      return ['devCurrent', { b }];
    case 'new':
      return d.opens === 'windowsUpdate' ? ['devHasNewFrom', { d: date(d.latest) }] : ['devHasNew', { b, x: d.latest ?? '' }];
    case 'nothingNewer':
      return ['devNothingOffered'];
    case 'notFound':
      return ['devNotFound'];
    case 'couldNotCheck':
      return ['devCouldNot', { b }];
    case 'askVendor':
      return ['devAsk', { b }];
    case 'notChecked':
      return ['devNotYet'];
  }
}
