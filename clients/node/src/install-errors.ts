import { EokaError } from './errors.js';

/** Installing or verifying Chrome or the eoka-server binary failed. */
export class InstallationError extends EokaError {}
