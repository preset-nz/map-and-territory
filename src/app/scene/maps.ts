import { useOrderAt } from '../mirror';
import { MAPS_PATH } from './frame';

/** The campaign's maps, in the scene panel's order. */
export function useMapIds(): readonly string[] {
  return useOrderAt(MAPS_PATH, 'maps');
}
