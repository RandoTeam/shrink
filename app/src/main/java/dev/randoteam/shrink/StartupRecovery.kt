package dev.randoteam.shrink

/** Флаг завершения стартовой очистки staging/истории (используется UI и E2E-тестами). */
object StartupRecovery {
    @Volatile var completed: Boolean = false
}
