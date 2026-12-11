class Cleanup {
    void loop(Runnable[] tasks) {
        for (Runnable task : tasks) {
            try {
                task.run();
            } finally {
                if (tasks.length > 1) {
                    continue;
                }
                break;
            }
        }
    }
}
