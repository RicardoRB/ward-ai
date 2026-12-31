try:
    load()
except ValueError:
    print("failed")
    raise

try:
    run()
except KeyboardInterrupt:
    raise
except BaseException:
    log()

try:
    run()
except KeyboardInterrupt:
    raise
except:
    log()

try:
    run()
except (KeyboardInterrupt, SystemExit):
    raise
except BaseException:
    log()

try:
    run()
except FileNotFoundError:
    raise
except OSError as error:
    log(error)

try:
    run()
except KeyError:
    raise
except ValueError:
    log()
except Exception:
    log()

try:
    run()
except CustomError:
    raise
except:
    log()


class AppError(Exception):
    pass


class NotFound(AppError):
    pass


class Gone(NotFound):
    pass


try:
    run()
except NotFound:
    raise
except AppError:
    log()

try:
    run()
except Gone:
    raise
except AppError:
    log()

try:
    run()
except decimal.FloatOperation:
    raise
except TypeError:
    log()

try:
    run()
except decimal.FloatOperation:
    raise
except ArithmeticError:
    log()

try:
    run()
except FloatOperation:
    raise
except decimal.DecimalException:
    log()

try:
    run()
except json.JSONDecodeError:
    raise
except ValueError:
    log()

try:
    run()
except subprocess.CalledProcessError:
    raise
except subprocess.SubprocessError:
    log()

try:
    run()
except socket.gaierror:
    raise
except OSError:
    log()

try:
    run()
except (asyncio.TimeoutError, ValueError):
    raise
except Exception:
    log()


class Base(Exception):
    pass


class Child(Base):
    pass


try:
    run()
except (Child, KeyError):
    raise
except Base:
    log()
