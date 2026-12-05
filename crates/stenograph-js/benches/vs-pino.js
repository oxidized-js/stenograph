import { Bench } from "tinybench"
import pino from "pino"
import { createLogger } from "../dist/index.js"
import { once } from 'node:events'

const pinoDest = pino.destination({ dest: '/dev/null', sync: false });
await once(pinoDest, 'ready')
const pinoLog = pino( { base: null }, pinoDest )
const pinoChild = pinoLog.child( { service: "auth", env: "prod" } )

const stenoLog = createLogger( { stdout: false, file: "/dev/null" } )
const stenoChild = stenoLog.child( { service: "auth", env: "prod" } )

const bench = new Bench( { time: 2000, warmupTime: 500 } )

bench
.add( "Pino (flat)", () =>
{
	pinoLog.info( "hello world" )
}, { afterAll: () => pinoDest.flushSync() } )
.add( "Stenograph (flat)", () =>
{
	stenoLog.info( "hello world" )
}, { afterAll: () => stenoLog.flush() } )
.add( "Pino (object meta)", () =>
{
	pinoLog.info( { reqId: 42, ok: true, path: "/api/v1/users" }, "request handled" )
}, { afterAll: () => pinoDest.flushSync() } )
.add( "Stenograph (object meta)", () =>
{
	stenoLog.info( { reqId: 42, ok: true, path: "/api/v1/users" }, "request handled" )
}, { afterAll: () => stenoLog.flush() } )
.add( "Pino (child + meta)", () =>
{
	pinoChild.info( { reqId: 42, latency: 12.4 }, "child log" )
}, { afterAll: () => pinoDest.flushSync() } )
.add( "Stenograph (child + meta)", () =>
{
	stenoChild.info( { reqId: 42, latency: 12.4 }, "child log" )
}, { afterAll: () => stenoLog.flush() } )

await bench.run()
console.table( bench.table() )
