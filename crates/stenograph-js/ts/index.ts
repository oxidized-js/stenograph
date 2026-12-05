import { Stenograph, type TransportConfig } from "../index.js"

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal"
export type LogMeta = Record<string, unknown>

const LEVEL_WEIGHT: Record<LogLevel, number> = {
	trace: 10,
	debug: 20,
	info: 30,
	warn: 40,
	error: 50,
	fatal: 60,
}

export interface LoggerOptions extends TransportConfig {
	level?: LogLevel
	autoFlushOnExit?: boolean
}

export class Logger {
	private readonly _native: Stenograph
	
	private _minWeight: number
	
	private constructor(native: Stenograph, minWeight: number) {
		this._native = native
		this._minWeight = minWeight
	}
	
	static create(options: LoggerOptions = {}): Logger {
		const native = new Stenograph({
			stdout: options.stdout ?? true,
			file: options.file,
		})
		const logger = new Logger(native, LEVEL_WEIGHT[options.level ?? "info"])
		
		if( options.autoFlushOnExit ?? true ) {
			const drain = () => logger.flush()
			process.once("beforeExit", drain)
			process.once("exit", drain)
		}
		
		return logger
	}
	
	child(bindings: LogMeta): Logger {
		return new Logger(this._native.child(bindings), this._minWeight)
	}
	
	setLevel(level: LogLevel): void {
		this._minWeight = LEVEL_WEIGHT[level]
	}
	
	private _write(weight: number, msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		if( weight < this._minWeight ) return
		
		if( typeof msgOrMeta === "string" ) {
			this._native.log(weight, msgOrMeta, undefined)
		}
		else {
			this._native.log(weight, maybeMsg ?? "", msgOrMeta)
		}
	}
	
	trace(msg: string): void
	trace(meta: LogMeta, msg?: string): void
	trace(msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		this._write(10, msgOrMeta, maybeMsg)
	}
	
	debug(msg: string): void
	debug(meta: LogMeta, msg?: string): void
	debug(msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		this._write(20, msgOrMeta, maybeMsg)
	}
	
	info(msg: string): void
	info(meta: LogMeta, msg?: string): void
	info(msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		this._write(30, msgOrMeta, maybeMsg)
	}
	
	warn(msg: string): void
	warn(meta: LogMeta, msg?: string): void
	warn(msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		this._write(40, msgOrMeta, maybeMsg)
	}
	
	error(msg: string): void
	error(meta: LogMeta, msg?: string): void
	error(msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		this._write(50, msgOrMeta, maybeMsg)
	}
	
	fatal(msg: string): void
	fatal(meta: LogMeta, msg?: string): void
	fatal(msgOrMeta: string | LogMeta, maybeMsg?: string): void {
		this._write(60, msgOrMeta, maybeMsg)
	}
	
	flush(): void {
		this._native.flush()
	}
}

export const createLogger = (options?: LoggerOptions): Logger => {
	return Logger.create(options)
}
