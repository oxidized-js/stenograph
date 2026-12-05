import { createLogger } from "../ts"


const logger = createLogger({
	level: "info",
	stdout: true
})

logger.info("Msg from main logger")
//logger.flush()
const childLogger = logger.child({"logger-child": "hi"})

childLogger.info("Msg from child!")
//childLogger.flush()

